// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Changing cells: the editor in the active cell and clearing. Every
//! change goes through the edit log as one step, so one undo takes
//! back one paste or one cleared range. The clipboard is in
//! `clipboard.rs`.

use grid_core::{ColumnId, ColumnSpec, ColumnType, Edit, RowId, Value, validate_edits};
use grid_formats::{Export, ExportOptions, describe_invalid, export_delimited};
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
    /// While the row is not loaded in a paged grid, it is where the
    /// row last was, and the editor is not drawn there.
    pub cell: Cell,
    /// The row and column edited, by ID. When a change to the rows or
    /// columns leaves the active cell on another row or column, as
    /// when the row is filtered out or deleted, the editor closes
    /// rather than move to it.
    pub(crate) row: Option<RowId>,
    pub(crate) column: Option<ColumnId>,
    /// The row is not loaded in a paged grid: the editor keeps its
    /// text and waits for the row.
    pub(crate) away: bool,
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

    /// Whether the edited row is loaded, so the editor is drawn in
    /// [`cell`](Self::cell). Always true over a table. In a paged
    /// grid, while the row is not loaded (after a new query, or when
    /// its rows were dropped from memory while scrolling), the editor
    /// stays open with its text, is not drawn, and refuses to commit;
    /// it comes back on the row when the row is loaded again.
    pub fn is_shown(&self) -> bool {
        !self.away
    }
}

impl GridState {
    pub(crate) fn refuse(&mut self, reason: String, cx: &mut Context<Self>) {
        cx.emit(GridEvent::Refused(reason));
    }

    /// Applies edits as one undo step, once the columns' rules and the
    /// read-only columns and cells allow them.
    pub(crate) fn apply(&mut self, edits: &[Edit], cx: &mut Context<Self>) -> Result<(), String> {
        if edits.is_empty() {
            return Ok(());
        }
        // The app's changes first, so the rows it added are known.
        self.sync_bound(cx);
        self.check_edits(edits)?;
        let (sent, version) = (self.send_paged(edits), self.table().version());
        let done = sent.unwrap_or_else(|| self.log.apply(&mut self.source, edits).map(drop));
        if let Err(error) = done {
            self.after_refused(version, cx);
            return Err(error.to_string());
        }
        self.changed(cx);
        Ok(())
    }

    fn check_edits(&self, edits: &[Edit]) -> Result<(), String> {
        let specs = self.table().specs();
        // Rows are added, deleted and moved only on a table that takes
        // edits, whatever the action that asks.
        if edits.iter().any(Edit::is_structural) && self.is_read_only() {
            return Err(crate::rows::READ_ONLY.to_owned());
        }
        for edit in edits {
            let Edit::SetCell { row, column, .. } = edit else { continue };
            if self.locked.contains(&(*row, column.clone())) {
                return Err("the cell is read-only".to_owned());
            }
            if specs.iter().any(|spec| spec.id == *column && !self.takes_edits(spec)) {
                return Err("the column is read-only".to_owned());
            }
        }
        self.check_declared(edits)?;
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
        let schema = *self.columns.get(column)?;
        if let Some(value) = self.paged_value(row, schema) {
            return value.cloned();
        }
        let result = self.result();
        let ViewRow::Data { row, id, .. } = result.rows.get(row)? else { return None };
        Some(self.table().get(self.position_of(*row, *id)?, schema))
    }

    /// Whether a cell takes edits: its column is editable and the host
    /// has not made the cell read-only.
    pub fn is_cell_editable(&mut self, row: usize, column: usize) -> bool {
        let Some(id) = self.row_id(row) else { return false };
        match self.spec(column) {
            Some(spec) => self.takes_edits(spec) && !self.locked.contains(&(id, spec.id.clone())),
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
        let value = self.parse_for(column, text, &spec).map_err(|error| error.to_string())?;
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
        let Some(id) = self.row_id(cell.row) else { return false };
        if spec.ty != ColumnType::Bool || self.editing.is_some() {
            return false;
        }
        let on = matches!(self.cell_value(cell.row, cell.column), Some(Value::Bool(true)));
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
        // On a pivot, opening a figure drills through to its rows.
        if replace.is_none() && self.editing.is_none() && self.drill(cell, cx) {
            return;
        }
        if self.editing.is_some() || !self.is_cell_editable(cell.row, cell.column) {
            return;
        }
        let text = replace.map_or_else(|| self.plain_text(cell.row, cell.column), str::to_owned);
        let line = LineEdit::new(text);
        let original = self.cell_value(cell.row, cell.column).unwrap_or(Value::Null);
        let (row, column) = (self.row_id(cell.row), self.spec(cell.column).map(|s| s.id.clone()));
        self.editing = Some(Editing {
            cell,
            row,
            column,
            away: false,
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
        if self.is_paged() {
            // Found by ID now, so the edit never goes to the row that
            // took the place it was at.
            let at = editing.row.and_then(|id| self.paged_position(id).flatten());
            let Some(row) = at else {
                let why = "the row being edited is not loaded".to_owned();
                editing.error = Some(why.clone());
                self.editing = Some(editing);
                cx.emit(GridEvent::Refused(why));
                cx.notify();
                return false;
            };
            editing.cell.row = row;
        }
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
    pub(crate) fn targets(&mut self, range: CellRange) -> (Vec<RowId>, Vec<ColumnSpec>) {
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
        let spans = self.selected_spans();
        if self.unless_loaded(&spans, "clear", |state, cx| state.clear_selection(cx), cx) {
            return;
        }
        let mut edits = Vec::new();
        for range in ranges {
            let (rows, columns) = self.targets(range);
            for row in &rows {
                let open = |spec: &&ColumnSpec| {
                    self.takes_edits(spec) && !self.locked.contains(&(*row, spec.id.clone()))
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

    /// The rows of each selected range, top and bottom.
    pub(crate) fn selected_spans(&self) -> Vec<(usize, usize)> {
        self.selection.ranges.iter().map(CellRange::rows).collect()
    }

    /// The rows and columns shown, in their order, as delimited text.
    /// Group rows are left out. Over a paged source this holds no rows:
    /// [`export_text_with`](Self::export_text_with) fetches them.
    pub fn export_text(&mut self, options: ExportOptions) -> Export {
        let result = self.result();
        let rows: Vec<usize> = (result.rows.iter())
            .filter_map(|row| match row {
                ViewRow::Data { row, id, .. } => self.position_of(*row, *id),
                _ => None,
            })
            .collect();
        export_delimited(self.source.table(), rows, &self.columns, options)
    }
}
