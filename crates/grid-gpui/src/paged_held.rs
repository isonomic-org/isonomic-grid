// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Edits over rows of a paged source that are not loaded: the rows
//! the edit touches are fetched first, in pages, and then the edit
//! runs as it would over loaded rows, against the selection it was
//! asked for, and goes to the source as one batch.

use std::collections::HashMap;

use grid_core::{RowId, Value};
use grid_interact::Selection;
use grid_query::PagedRow;
use ui::Context;

use crate::state::GridState;

/// What runs once the rows are in.
pub(crate) type Then = Box<dyn FnOnce(&mut GridState, &mut Context<GridState>)>;

/// An edit that waits for its rows.
pub(crate) struct Waiting {
    /// What the edit is, for its refusal: "clear", "fill", ...
    pub(crate) what: &'static str,
    /// The selection the edit was asked over.
    pub(crate) selection: Selection,
    /// The columns shown when it was asked, by their place in the
    /// schema: the selection names columns by where they are shown.
    pub(crate) columns: Vec<usize>,
    /// The view rows fetched.
    pub(crate) start: usize,
    pub(crate) end: usize,
    pub(crate) then: Then,
}

/// Rows fetched for an edit, held while it runs, by view row.
#[derive(Default)]
pub(crate) struct Held {
    start: usize,
    rows: Vec<PagedRow>,
    /// Where each held row is among them, by ID.
    by_id: HashMap<RowId, usize>,
    /// An edit is running over held rows: rows still missing then are
    /// refused, not fetched again.
    pub(crate) running: bool,
}

impl Held {
    fn row(&self, row: usize) -> Option<&PagedRow> {
        self.rows.get(row.checked_sub(self.start)?)
    }

    /// A held row's ID.
    pub(crate) fn id(&self, row: usize) -> Option<RowId> {
        self.row(row).map(|row| row.id)
    }

    /// A held row's value, by its ID and the column's place in the
    /// schema.
    pub(crate) fn value_of(&self, id: RowId, schema: usize) -> Option<Value> {
        self.rows.get(*self.by_id.get(&id)?)?.values.get(schema).cloned()
    }

    /// A held row's value, by the column's place in the schema.
    pub(crate) fn value(&self, row: usize, schema: usize) -> Option<&Value> {
        self.row(row)?.values.get(schema)
    }
}

impl GridState {
    /// Runs `then` now when every row of the spans is loaded, and
    /// returns false. Otherwise fetches the rows first and runs it once
    /// they are in, over the selection as it is now, and returns true;
    /// past what one fetch may take, or while it runs over rows already
    /// fetched, the edit is refused with the reason, and true returned.
    pub(crate) fn unless_loaded(
        &mut self,
        spans: &[(usize, usize)],
        what: &'static str,
        then: impl FnOnce(&mut GridState, &mut Context<GridState>) + 'static,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.all_loaded(spans) {
            return false;
        }
        let Some(paged) = self.paged.as_deref() else { return false };
        if paged.asks.held.running {
            self.refuse(format!("cannot {what} rows that are not loaded"), cx);
            return true;
        }
        let last = paged.rows.row_count().saturating_sub(1);
        let start = spans.iter().map(|span| span.0).min().unwrap_or(0);
        let end = spans.iter().map(|span| span.1.min(last)).max().unwrap_or(0);
        let most = paged.rows.max_gather_rows();
        if end.saturating_sub(start) >= most {
            let why =
                format!("cannot {what} more than {most} rows at once while some are not loaded");
            self.refuse(why, cx);
            return true;
        }
        let (selection, columns) = (self.selection.clone(), self.columns.clone());
        let then = Box::new(then);
        let waiting = Waiting { what, selection, columns, start, end: end + 1, then };
        self.gather_for_edit(start..end + 1, waiting, cx);
        true
    }

    /// The rows an edit waited for are in: runs it over them.
    pub(crate) fn run_held(
        &mut self,
        rows: Vec<PagedRow>,
        waiting: Waiting,
        cx: &mut Context<Self>,
    ) {
        // The selection names columns by where they are shown: one
        // moved or hidden meanwhile would take the edit elsewhere.
        if self.columns != waiting.columns {
            let what = waiting.what;
            let why = format!("could not {what}: the columns changed before the rows were in");
            return self.refuse(why, cx);
        }
        // Rows past the end, which a count not known yet laid out,
        // are not edited: the edit stops at the last row there is.
        let mut selection = waiting.selection;
        if rows.len() < waiting.end - waiting.start {
            let last = (waiting.start + rows.len()).saturating_sub(1);
            for range in &mut selection.ranges {
                range.anchor.row = range.anchor.row.min(last);
                range.head.row = range.head.row.min(last);
            }
            selection.active.row = selection.active.row.min(last);
        }
        let Some(paged) = self.paged.as_deref_mut() else { return };
        let by_id = rows.iter().enumerate().map(|(at, row)| (row.id, at)).collect();
        paged.asks.held = Held { start: waiting.start, rows, by_id, running: true };
        // The edit runs over the selection it was asked for, which is
        // the selection again, as if it had run at once.
        self.selection = selection;
        self.hold_selection();
        cx.emit(crate::state::GridEvent::SelectionChanged);
        (waiting.then)(self, cx);
        if let Some(paged) = self.paged.as_deref_mut() {
            paged.asks.held = Held::default();
        }
        cx.notify();
    }
}
