// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Changing cells: the editor in the active cell, clearing, and the
//! clipboard. Every change goes through the edit log as one step, so
//! one undo takes back one paste or one cleared range.

use grid_core::limits::{MAX_EXPORT_ROWS, MAX_PASTE_BYTES};
use grid_core::{ColumnId, ColumnSpec, ColumnType, Edit, RowId, Value, validate_edits};
use grid_formats::{
    Export, ExportOptions, describe_invalid, export_delimited, parse_value, paste_edits,
    read_delimited, write_delimited,
};
use grid_interact::{Cell, CellRange, LineEdit};
use grid_query::ViewRow;
use ui::Context;

use crate::state::{GridEvent, GridState};

/// The most cells one paste or one clear may change.
pub(crate) const MOST_CELLS: usize = 200_000;

/// A cell being edited.
#[derive(Clone, Debug, PartialEq)]
pub struct Editing {
    /// The cell, by view position; it follows its row when rows move.
    pub cell: Cell,
    /// The text and caret.
    pub line: LineEdit,
    /// Why the last attempt to commit was refused.
    pub error: Option<String>,
    /// Whether the edit began from the cell's own text. Then the arrow
    /// keys move the caret; in an edit begun by typing they confirm
    /// and move to the next cell.
    pub amend: bool,
    /// The cell's value when the edit began, or when the user was last
    /// told a newer one arrived. A commit over a value that changed
    /// since is held back once, so the user sees the change and
    /// chooses.
    pub(crate) original: Value,
    /// The listed choice the keyboard moved to, by place in the list;
    /// `None` until it moves. See [`GridState::highlighted_choice`].
    pub(crate) chosen: Option<usize>,
}

impl Editing {
    /// The text as edited so far.
    pub fn text(&self) -> &str {
        self.line.text()
    }
}

impl GridState {
    fn refuse(&mut self, reason: String, cx: &mut Context<Self>) {
        cx.emit(GridEvent::Refused(reason));
    }

    /// Applies edits as one undo step, once the columns' rules and the
    /// read-only cells allow them.
    pub(crate) fn apply(&mut self, edits: &[Edit], cx: &mut Context<Self>) -> Result<(), String> {
        if edits.is_empty() {
            return Ok(());
        }
        self.check_edits(edits)?;
        self.log.apply(&mut self.source, edits).map_err(|error| error.to_string())?;
        self.changed(cx);
        Ok(())
    }

    fn check_edits(&self, edits: &[Edit]) -> Result<(), String> {
        for edit in edits {
            if let Edit::SetCell { row, column, .. } = edit
                && self.locked.contains(&(*row, column.clone()))
            {
                return Err("the cell is read-only".to_owned());
            }
        }
        let specs = self.table().specs();
        validate_edits(specs, edits).map_err(|invalid| {
            let spec = specs.iter().find(|spec| spec.id == invalid.column);
            spec.map_or_else(
                || "a value broke a rule".to_owned(),
                |spec| describe_invalid(&invalid, spec),
            )
        })
    }

    /// A data cell's value, by view row and visible column.
    pub(crate) fn cell_value(&mut self, row: usize, column: usize) -> Option<Value> {
        let result = self.result();
        let ViewRow::Data { row, .. } = result.rows.get(row)? else { return None };
        let schema = *self.columns.get(column)?;
        Some(self.table().get(*row as usize, schema))
    }

    /// Whether a cell takes edits: its column is editable and the host
    /// has not made the cell read-only.
    pub fn is_cell_editable(&mut self, row: usize, column: usize) -> bool {
        let Some(id) = self.row_id(row) else { return false };
        match self.spec(column) {
            Some(spec) => spec.editable && !self.locked.contains(&(id, spec.id.clone())),
            None => false,
        }
    }

    /// Makes one cell read-only, or editable again, by row ID. A
    /// read-only column stays read-only whatever its cells say.
    pub fn set_cell_read_only(&mut self, row: RowId, column: &ColumnId, read_only: bool) {
        if read_only {
            self.locked.insert((row, column.clone()));
        } else {
            self.locked.remove(&(row, column.clone()));
        }
    }

    /// Sets a cell from typed text. An error says why the text is not
    /// a value of the column's type, or why the source refused it.
    pub fn set_cell_text(
        &mut self,
        row: usize,
        column: usize,
        text: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let id = self.row_id(row).ok_or("not a data row")?;
        let spec = self.spec(column).ok_or("no such column")?.clone();
        let value = parse_value(text, &spec).map_err(|error| error.to_string())?;
        self.apply(&[Edit::SetCell { row: id, column: spec.id, value }], cx)
    }

    /// Flips the active cell if it holds a yes or no: true becomes
    /// false, and false or nothing becomes true. Says whether the cell
    /// was one. One step of undo, like any edit.
    pub fn toggle_cell(&mut self, cx: &mut Context<Self>) -> bool {
        let cell = self.selection.active;
        if !self.is_cell_editable(cell.row, cell.column) {
            return false;
        }
        let Some(spec) = self.spec(cell.column).cloned() else { return false };
        let (Some(id), Some(schema)) =
            (self.row_id(cell.row), self.columns.get(cell.column).copied())
        else {
            return false;
        };
        if spec.ty != ColumnType::Bool || self.editing.is_some() {
            return false;
        }
        let row = self.result().rows.get(cell.row).and_then(|row| match row {
            ViewRow::Data { row, .. } => Some(*row as usize),
            ViewRow::Group { .. } => None,
        });
        let Some(row) = row else { return false };
        let on = matches!(self.table().get(row, schema), Value::Bool(true));
        let edit = Edit::SetCell { row: id, column: spec.id, value: Value::Bool(!on) };
        self.apply(&[edit], cx).is_ok()
    }

    /// The cell being edited, if any.
    pub fn editing(&self) -> Option<&Editing> {
        self.editing.as_ref()
    }

    /// Starts editing the active cell. `replace` is what the user
    /// typed to start; without it the cell's text is kept to amend.
    pub fn begin_edit(&mut self, replace: Option<&str>, cx: &mut Context<Self>) {
        let cell = self.selection.active;
        if self.editing.is_some() || !self.is_cell_editable(cell.row, cell.column) {
            return;
        }
        let text = replace.map_or_else(|| self.plain_text(cell.row, cell.column), str::to_owned);
        let line = LineEdit::new(text);
        let original = self.cell_value(cell.row, cell.column).unwrap_or(Value::Null);
        self.editing = Some(Editing {
            cell,
            line,
            error: None,
            amend: replace.is_none(),
            original,
            chosen: None,
        });
        cx.notify();
    }

    /// Changes the line being edited. Any change clears the last
    /// refusal.
    pub fn edit_line(&mut self, change: impl FnOnce(&mut LineEdit), cx: &mut Context<Self>) {
        if let Some(editing) = &mut self.editing {
            change(&mut editing.line);
            editing.error = None;
            editing.chosen = None;
            cx.notify();
        }
    }

    /// Closes the editor and keeps the cell as it was.
    pub fn cancel_edit(&mut self, cx: &mut Context<Self>) {
        if self.editing.take().is_some() {
            cx.notify();
        }
    }

    /// Writes the edited text to its cell. On a refusal the editor
    /// stays open and carries the reason. `true` when nothing is
    /// left being edited.
    pub fn commit_edit(&mut self, cx: &mut Context<Self>) -> bool {
        // A choice editor commits the choice it has on; what is
        // committed is what the editor then shows.
        let Some(text) = self.resolved_text() else { return true };
        let Some(mut editing) = self.editing.take() else { return true };
        let Cell { row, column } = editing.cell;
        let now = self.cell_value(row, column).unwrap_or(Value::Null);
        if !now.same_key(&editing.original) {
            let shown = self.plain_text(row, column);
            let shown = if shown.is_empty() { "an empty cell".to_owned() } else { shown };
            editing.error =
                Some(format!("a newer value arrived: {shown}. Enter keeps yours, Escape keeps it"));
            editing.original = now;
            self.editing = Some(editing);
            cx.notify();
            return false;
        }
        if text != editing.text() {
            editing.line = LineEdit::new(text);
            editing.chosen = None;
        }
        match self.set_cell_text(row, column, editing.text(), cx) {
            Ok(()) => true,
            Err(error) => {
                self.editing = Some(Editing { error: Some(error), ..editing });
                cx.notify();
                false
            }
        }
    }

    /// The data rows of a range, and its columns.
    fn targets(&mut self, range: CellRange) -> (Vec<RowId>, Vec<ColumnSpec>) {
        let ((top, bottom), (left, right)) = (range.rows(), range.columns());
        let bottom = bottom.min(self.row_count().saturating_sub(1));
        let rows = (top..=bottom).filter_map(|row| self.row_id(row)).collect();
        let columns = (left..=right).filter_map(|column| self.spec(column).cloned()).collect();
        (rows, columns)
    }

    /// Empties every editable cell in the selection, as one step.
    pub fn clear_selection(&mut self, cx: &mut Context<Self>) {
        let ranges = self.selection.ranges.clone();
        let cells: usize = ranges.iter().map(CellRange::cell_count).sum();
        if cells > MOST_CELLS {
            return self.refuse(format!("{cells} cells is too many to clear at once"), cx);
        }
        let mut edits = Vec::new();
        for range in ranges {
            let (rows, columns) = self.targets(range);
            for row in &rows {
                let open = |spec: &&ColumnSpec| {
                    spec.editable && !self.locked.contains(&(*row, spec.id.clone()))
                };
                for spec in columns.iter().filter(open) {
                    let (row, column) = (*row, spec.id.clone());
                    edits.push(Edit::SetCell { row, column, value: Value::Null });
                }
            }
        }
        if let Err(reason) = self.apply(&edits, cx) {
            self.refuse(reason, cx);
        }
    }

    /// The last selected range as tab-separated text.
    pub fn copy_text(&mut self) -> String {
        self.copied().text
    }

    /// The last selected range as tab-separated text, for the
    /// clipboard: at most the export limit of rows. When rows were left
    /// out it says so with a [`GridEvent::Notice`].
    pub fn copy(&mut self, cx: &mut Context<Self>) -> Export {
        let copied = self.copied();
        if copied.truncated {
            let rows = copied.rows;
            cx.emit(GridEvent::Notice(format!("only the first {rows} rows were copied")));
        }
        copied
    }

    fn copied(&mut self) -> Export {
        let Some(range) = self.selection.ranges.last().copied() else {
            return Export { text: String::new(), rows: 0, truncated: false };
        };
        let ((top, bottom), (left, right)) = (range.rows(), range.columns());
        let bottom = bottom.min(self.row_count().saturating_sub(1));
        let end = bottom.min(top.saturating_add(MAX_EXPORT_ROWS - 1));
        let mut lines = Vec::new();
        for row in top..=end {
            lines.push(
                (left..=right).map(|column| self.plain_text(row, column)).collect::<Vec<_>>(),
            );
        }
        let rows = lines.len();
        Export { text: write_delimited(lines, '\t'), rows, truncated: end < bottom }
    }

    /// The rows and columns shown, in their order, as delimited text.
    /// Group rows are left out.
    pub fn export_text(&mut self, options: ExportOptions) -> Export {
        let result = self.result();
        let rows = result.rows.iter().filter_map(|row| match row {
            ViewRow::Data { row, .. } => Some(*row as usize),
            ViewRow::Group { .. } => None,
        });
        export_delimited(self.source.table(), rows, &self.columns, options)
    }

    /// Pastes tab-separated text with its top-left field on the active
    /// cell. One field pasted over a larger selection fills it. Rows
    /// past the last one shown become new rows. Text a column cannot
    /// hold refuses the whole paste.
    pub fn paste_text(&mut self, text: &str, cx: &mut Context<Self>) {
        if text.len() > MAX_PASTE_BYTES {
            cx.emit(GridEvent::Refused("the pasted text is too large".to_owned()));
            return;
        }
        let mut fields = read_delimited(text, '\t');
        if fields.last().is_some_and(|line| line.iter().all(String::is_empty)) {
            fields.pop();
        }
        let Some(range) = self.selection.ranges.last().copied() else { return };
        let active = self.selection.active;
        let single = fields.len() == 1 && fields[0].len() == 1;
        let (range, fill) = if single && range.cell_count() > 1 {
            (range, true)
        } else {
            let wide = fields.iter().map(Vec::len).max().unwrap_or(0);
            let last = Cell {
                row: active.row + fields.len().saturating_sub(1),
                column: active.column + wide.saturating_sub(1),
            };
            (CellRange { anchor: active, head: last }, false)
        };
        if fields.is_empty() {
            return;
        }
        if range.cell_count() > MOST_CELLS {
            return self.refuse(format!("{} cells is too many to paste", range.cell_count()), cx);
        }
        let (mut rows, columns) = self.targets(range);
        if columns.is_empty() {
            // Nowhere to put a field: rows of nothing help nobody.
            return;
        }
        if fill {
            fields = vec![vec![fields[0][0].clone(); columns.len()]; rows.len()];
        } else {
            // Group rows in the way are stepped over: each pasted line
            // lands on the next data row for as long as there is one.
            let mut next = range.rows().1 + 1;
            let count = self.row_count();
            while rows.len() < fields.len() && next < count {
                rows.extend(self.row_id(next));
                next += 1;
            }
        }
        let all = self.table().specs().to_vec();
        let pasted = paste_edits(&fields, &rows, &columns, &all)
            .map_err(|error| error.to_string())
            .and_then(|edits| self.apply(&edits, cx));
        match pasted {
            Ok(()) => {
                let most = self.row_count().saturating_sub(1);
                let head = Cell {
                    row: range.rows().1.min(most),
                    column: range.columns().1.min(self.column_count().saturating_sub(1)),
                };
                let anchor = Cell { row: range.rows().0, column: range.columns().0 };
                self.selection.click(anchor, false, false);
                self.selection.click(head, true, false);
                self.hold_selection();
                cx.emit(GridEvent::SelectionChanged);
                cx.notify();
            }
            Err(reason) => self.refuse(reason, cx),
        }
    }
}
