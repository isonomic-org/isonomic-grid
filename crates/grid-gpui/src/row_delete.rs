// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Deleting rows: those the selection touches, or every row a filter
//! keeps, each as one step of undo, with the count said politely to
//! assistive technology ("2 rows deleted").

use grid_core::{Edit, Filter, RowId};
use ui::Context;

use crate::rows::MOST_ROWS;
use crate::state::{GridEvent, GridState};

/// "1 row", "3 rows".
pub(crate) fn rows_text(count: usize) -> String {
    match count {
        1 => "1 row".to_owned(),
        count => format!("{count} rows"),
    }
}

impl GridState {
    /// Deletes every data row the selection touches, as one step.
    /// Says how many went. Refused on a read-only table, and over
    /// rows of a paged source that are not loaded.
    pub fn delete_rows(&mut self, cx: &mut Context<Self>) -> usize {
        if self.refuse_read_only(cx) {
            return 0;
        }
        let spans = self.selected_spans();
        if self.unless_loaded(
            &spans,
            "delete",
            |state, cx| {
                state.delete_rows(cx);
            },
            cx,
        ) {
            return 0;
        }
        let rows = self.selected_rows();
        self.delete_ids(rows, cx)
    }

    /// Deletes every row of the table the filter keeps, whether or not
    /// the view shows it (filtered out, hidden or on another page), as
    /// one step of undo. The filter is read by the same rules as the
    /// view's. Says how many went; none kept deletes nothing and is no
    /// step. Refused, with [`GridEvent::Refused`], on a read-only table,
    /// over a paged source (whose rows are not all here), for a filter
    /// the table cannot answer, past [`MOST_ROWS`] rows and when a row
    /// kept has read-only cells.
    pub fn delete_rows_where(&mut self, filter: &Filter, cx: &mut Context<Self>) -> usize {
        if self.refuse_read_only(cx) {
            return 0;
        }
        if self.paged.is_some() {
            let why = "rows of a paged source cannot be deleted by a filter";
            cx.emit(GridEvent::Refused(why.to_owned()));
            return 0;
        }
        let kept = self
            .types
            .check_filter(filter, self.table().specs())
            .and_then(|()| grid_query::matching(self.table(), filter));
        let kept = match kept {
            Ok(kept) => kept,
            Err(error) => {
                cx.emit(GridEvent::Refused(format!("could not delete: {error}")));
                return 0;
            }
        };
        let table = self.table();
        let rows: Vec<RowId> =
            kept.ones().into_iter().filter_map(|at| table.row_id(at as usize)).collect();
        self.delete_ids(rows, cx)
    }

    /// Deletes these rows as one step and says how many went.
    fn delete_ids(&mut self, rows: Vec<RowId>, cx: &mut Context<Self>) -> usize {
        if rows.is_empty() {
            return 0;
        }
        if rows.len() > MOST_ROWS {
            let count = rows.len();
            cx.emit(GridEvent::Refused(format!("{count} rows is too many to delete at once")));
            return 0;
        }
        if rows.iter().any(|row| self.row_locked(*row)) {
            cx.emit(GridEvent::Refused("a row with read-only cells cannot be deleted".into()));
            return 0;
        }
        let edits: Vec<Edit> = rows.iter().map(|row| Edit::DeleteRow { row: *row }).collect();
        match self.apply(&edits, cx) {
            Ok(()) => {
                // A paged source's rows go, and their marks with them,
                // when it confirms.
                for row in rows.iter().filter(|_| self.paged.is_none()) {
                    self.marks.forget(*row);
                }
                self.announce(format!("{} deleted", rows_text(rows.len())));
                rows.len()
            }
            Err(reason) => {
                cx.emit(GridEvent::Refused(reason));
                0
            }
        }
    }

    fn row_locked(&self, row: RowId) -> bool {
        self.locked.iter().any(|(locked, _)| *locked == row)
    }
}
