// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Copy, cut and paste. A copy carries tab-separated text, which any
//! spreadsheet reads, and beside it the typed payload, which a grid
//! reads: values with their columns' types, formats and choices, so a
//! paste keeps numbers, dates, decimals and choices exactly. A paste
//! takes the payload when it belongs to the text and the text
//! otherwise; either way it is checked like any edit and applied all
//! or nothing, as one step of undo.

use grid_core::Value;
use grid_core::limits::MAX_EXPORT_ROWS;
use grid_formats::{Clip, ClipColumn, Export, Pasted, write_delimited};
use grid_interact::{Cell, CellRange};
use ui::Context;

use crate::edit::MOST_CELLS;
use crate::state::{GridEvent, GridState};

/// What a copy hands the clipboard.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Copied {
    /// The cells as tab-separated text, with how many rows it holds.
    pub export: Export,
    /// The same cells as values with their columns. `None` when the
    /// range holds a group row or a row not loaded yet, whose cells
    /// have no values to carry.
    pub clip: Option<Clip>,
}

impl Copied {
    /// The typed payload to put beside the text, tied to it. `None`
    /// when there is no clip or it is larger than a paste may be.
    pub fn payload(&self) -> Option<String> {
        self.clip.as_ref()?.encode(&self.export.text)
    }
}

impl GridState {
    /// The last selected range as tab-separated text.
    pub fn copy_text(&mut self) -> String {
        self.copied().export.text
    }

    /// The last selected range as tab-separated text, for the
    /// clipboard: at most the export limit of rows. When rows were left
    /// out it says so with a [`GridEvent::Notice`].
    pub fn copy(&mut self, cx: &mut Context<Self>) -> Export {
        self.copy_cells(cx).export
    }

    /// The last selected range as text and as typed cells, for the
    /// clipboard: at most the export limit of rows. When rows were left
    /// out it says so with a [`GridEvent::Notice`].
    pub fn copy_cells(&mut self, cx: &mut Context<Self>) -> Copied {
        let copied = self.copied();
        if copied.export.truncated {
            let rows = copied.export.rows;
            cx.emit(GridEvent::Notice(format!("only the first {rows} rows were copied")));
        }
        copied
    }

    fn copied(&mut self) -> Copied {
        let Some(range) = self.selection.ranges.last().copied() else {
            let export = Export::new(String::new(), 0, false);
            return Copied { export, clip: None };
        };
        let ((top, bottom), (left, right)) = (range.rows(), range.columns());
        let bottom = bottom.min(self.row_count().saturating_sub(1));
        let end = bottom.min(top.saturating_add(MAX_EXPORT_ROWS - 1));
        let columns: Option<Vec<ClipColumn>> =
            (left..=right).map(|column| self.spec(column).map(ClipColumn::from)).collect();
        let mut clip = columns.map(|columns| Clip { columns, rows: Vec::new() });
        let mut lines = Vec::new();
        for row in top..=end {
            lines.push(
                (left..=right).map(|column| self.plain_text(row, column)).collect::<Vec<_>>(),
            );
            if self.row_id(row).is_none() {
                clip = None;
            }
            if let Some(clip) = &mut clip {
                let values = (left..=right)
                    .map(|column| self.cell_value(row, column).unwrap_or(Value::Null))
                    .collect();
                clip.rows.push(values);
            }
        }
        let rows = lines.len();
        let export = Export::new(write_delimited(lines, '\t'), rows, end < bottom);
        Copied { export, clip }
    }

    /// Pastes what a clipboard holds: the typed payload when there is
    /// one that was copied with this text, otherwise the text. See
    /// [`GridState::paste_text`] for where it lands.
    pub fn paste(&mut self, text: &str, payload: Option<&str>, cx: &mut Context<Self>) {
        match Pasted::read(text, payload) {
            Ok(pasted) => self.paste_cells(pasted, cx),
            Err(error) => self.refuse(error.to_string(), cx),
        }
    }

    /// Pastes copied cells as values: each keeps its value where the
    /// target column has the same type, and choices go by label. See
    /// [`GridState::paste_text`] for where they land.
    pub fn paste_clip(&mut self, clip: Clip, cx: &mut Context<Self>) {
        self.paste_cells(Pasted::Typed(clip), cx);
    }

    /// Pastes tab-separated text with its top-left field on the active
    /// cell. One field pasted over a larger selection fills it. Rows
    /// past the last one shown become new rows. Text a column cannot
    /// hold refuses the whole paste.
    pub fn paste_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.paste(text, None, cx);
    }

    fn paste_cells(&mut self, mut pasted: Pasted, cx: &mut Context<Self>) {
        // A read-only table takes no paste, nor the rows one would add.
        if self.refuse_read_only(cx) {
            return;
        }
        let Some(range) = self.selection.ranges.last().copied() else { return };
        let active = self.selection.active;
        let (range, fill) = if pasted.is_single() && range.cell_count() > 1 {
            (range, true)
        } else {
            let last = Cell {
                row: active.row.saturating_add(pasted.height().saturating_sub(1)),
                column: active.column.saturating_add(pasted.width().saturating_sub(1)),
            };
            (CellRange { anchor: active, head: last }, false)
        };
        if pasted.height() == 0 {
            return;
        }
        if range.cell_count() > MOST_CELLS {
            return self.refuse(format!("{} cells is too many to paste", range.cell_count()), cx);
        }
        let again = pasted.clone();
        let then = move |state: &mut Self, cx: &mut Context<Self>| state.paste_cells(again, cx);
        if self.unless_loaded(&[range.rows()], "paste over", then, cx) {
            return;
        }
        let (mut rows, columns) = self.targets(range);
        if columns.is_empty() {
            // Nowhere to put a field: rows of nothing help nobody.
            return;
        }
        if fill {
            pasted = pasted.filled(rows.len(), columns.len());
        } else {
            // Group rows in the way are stepped over: each pasted line
            // lands on the next data row for as long as there is one.
            let mut next = range.rows().1 + 1;
            let count = self.row_count();
            while rows.len() < pasted.height() && next < count {
                rows.extend(self.row_id(next));
                next += 1;
            }
        }
        let all = self.table().specs().to_vec();
        let applied = pasted
            .edits(&rows, &columns, &all)
            .map_err(|error| error.to_string())
            .and_then(|edits| self.apply(&edits, cx));
        match applied {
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
