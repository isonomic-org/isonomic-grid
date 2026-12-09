// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Queries over big tables worked out away from the window's thread.
//!
//! Over a table of at least [`BACKGROUND_ROWS`] rows (or the number
//! set with [`GridState::set_background_rows`]), a change of query or
//! an edit starts the query's work on the background executor, over a
//! snapshot of the table. The grid keeps showing the rows it had until
//! the new ones are in, then shows them at once. A newer query or edit
//! cancels the work under way, whose result is never shown. Below the
//! threshold every query runs at once, as it always has.

use std::rc::Rc;

use grid_core::{RowId, SourceError, ViewQuery};
use grid_query::{Cancel, ViewResult, ViewRow};
use ui::{AppContext as _, Context, Task};

use crate::pivot_ask::PivotDone;
use crate::pivot_table::PivotTable;
use crate::state::{GridEvent, GridState};

/// The number of rows from which a table's queries are worked out in
/// the background, unless set otherwise.
pub const BACKGROUND_ROWS: usize = 100_000;

/// Work on the rows in the background, as [`GridEvent::Computing`]
/// says it goes. More may come in later versions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Computing {
    /// A query or a pivot started in the background; the rows shown
    /// stay as they were until it finishes.
    Started,
    /// It finished and what it gave is shown.
    Finished,
    /// A newer query, an edit or a change of threshold made it
    /// unneeded; what it gives is never shown.
    Cancelled,
}

/// The background work of one grid.
pub(crate) struct Background {
    /// Tables with at least this many rows are worked out in the
    /// background; `None`, never.
    pub(crate) rows: Option<usize>,
    /// The view query being worked out.
    running: Option<Running>,
    /// The pivot being worked out.
    pivot: Option<PivotJob>,
    /// The number the next piece of work goes by.
    next: u64,
    /// A row added while the rows were worked out, to make active once
    /// it shows, and the row that was active then: if another is
    /// active by then, the selection was moved and stays.
    go_to: Option<(RowId, Option<RowId>)>,
}

impl Default for Background {
    fn default() -> Self {
        Self { rows: Some(BACKGROUND_ROWS), running: None, pivot: None, next: 0, go_to: None }
    }
}

/// A view query under way: over which version of the table, and the
/// flag that stops it. Dropping it stops it.
struct Running {
    id: u64,
    version: u64,
    query: ViewQuery,
    cancel: Cancel,
    _task: Task<()>,
}

/// A pivot under way, and what to run with it.
struct PivotJob {
    id: u64,
    version: u64,
    query: ViewQuery,
    done: PivotDone,
    _task: Task<()>,
}

impl Drop for Running {
    fn drop(&mut self) {
        self.cancel.cancel();
    }
}

impl GridState {
    /// Sets the number of rows from which this grid's queries are
    /// worked out in the background; `None` works every query out at
    /// once. Work under way that the new number makes unneeded is
    /// cancelled and its rows are worked out at once.
    pub fn set_background_rows(&mut self, rows: Option<usize>, cx: &mut Context<Self>) {
        if self.background.rows == rows {
            return;
        }
        self.background.rows = rows;
        if !self.is_big() && self.is_computing() {
            self.changed(cx);
        }
    }

    /// Works the rows out at once if they are being worked out in the
    /// background, for what must find rows in them now, such as a saved
    /// view's selection.
    pub(crate) fn rows_now(&mut self, cx: &mut Context<Self>) {
        if self.waiting_result().is_some() {
            self.cancel_running(cx);
        }
    }

    /// Makes a row added meanwhile active once the rows are in.
    pub(crate) fn go_to_later(&mut self, id: RowId) {
        let active = self.row_id(self.selection.active.row);
        self.background.go_to = Some((id, active));
    }

    /// Puts the rows shown in step with the table as edited, while the
    /// newer rows are worked out: each data row where it is now, and
    /// the rows deleted since left out, so that what is read of the
    /// rows shown by position (find, the figures of the selection,
    /// edits) reads the rows shown. Rows added show once the newer
    /// rows are in, and group figures stay as they were.
    fn rebase_shown(&mut self) {
        let table = self.source.table();
        let moved = self.shown.rows.iter().any(|row| match row {
            ViewRow::Data { row, id, .. } => table.row_id(*row as usize) != Some(*id),
            ViewRow::Group { .. } => false,
        });
        if !moved {
            return;
        }
        let old = &self.shown;
        let (mut rows, mut tree) = (Vec::with_capacity(old.rows.len()), Vec::new());
        let mut gone = 0;
        for (at, row) in old.rows.iter().enumerate() {
            let row = match row {
                ViewRow::Data { depth, id, .. } => match table.row_of(*id) {
                    Some(now) => ViewRow::Data { depth: *depth, row: now as u32, id: *id },
                    None => {
                        gone += 1;
                        continue;
                    }
                },
                group => group.clone(),
            };
            rows.push(row);
            if let Some(node) = old.tree.get(at) {
                tree.push(*node);
            }
        }
        let mut rebased =
            ViewResult::new(rows, old.matched.saturating_sub(gone), old.totals.clone());
        rebased.tree = tree;
        self.shown = Rc::new(rebased);
    }

    /// The number of rows from which queries are worked out in the
    /// background, if they ever are.
    pub fn background_rows(&self) -> Option<usize> {
        self.background.rows
    }

    /// Whether a query or a pivot is being worked out in the
    /// background. Meanwhile the grid shows the rows it had.
    pub fn is_computing(&self) -> bool {
        self.background.running.is_some() || self.background.pivot.is_some()
    }

    /// Whether this grid's queries run in the background: a table, not
    /// a paged source, of at least the threshold's rows.
    pub(crate) fn is_big(&self) -> bool {
        self.paged.is_none() && self.background.rows.is_some_and(|rows| self.table().len() >= rows)
    }

    /// The rows to show while the query is being worked out: the ones
    /// shown last. `None` when the result is to be had at once.
    pub(crate) fn waiting_result(&self) -> Option<Rc<ViewResult>> {
        let running = self.background.running.as_ref()?;
        let current =
            running.version == self.table().version() && running.query.same_as(&self.query);
        (current && self.source.cached(&self.query).is_none()).then(|| self.shown.clone())
    }

    /// Whether the data can answer a query. A big table is asked
    /// without running the query.
    pub(crate) fn try_query(&mut self, query: &ViewQuery) -> Result<(), SourceError> {
        if self.is_big() {
            return grid_query::check(self.table(), query);
        }
        self.source.view(query).map(drop)
    }

    /// Where a data row of the rows shown is in the table now. While a
    /// newer result is worked out, the rows shown may be from before
    /// an edit that moved rows; a row deleted since is nowhere.
    pub(crate) fn position_of(&self, row: u32, id: RowId) -> Option<usize> {
        let table = self.table();
        match table.row_id(row as usize) {
            Some(at) if at == id => Some(row as usize),
            _ => table.row_of(id),
        }
    }

    /// Starts the query's work in the background when the table is big
    /// and its result is not in yet, cancelling work for an older query
    /// or table. Called on every change of query or data.
    pub(crate) fn start_background(&mut self, cx: &mut Context<Self>) {
        self.restart_pivot(cx);
        let version = self.table().version();
        if !self.is_big() || self.source.cached(&self.query).is_some() {
            self.cancel_running(cx);
            return;
        }
        if let Some(running) = &self.background.running
            && running.version == version
            && running.query.same_as(&self.query)
        {
            return;
        }
        self.cancel_running(cx);
        self.rebase_shown();
        let (id, table, query, cancel) =
            (self.next_job(), self.source.snapshot(), self.query.clone(), Cancel::new());
        let work = cx.background_spawn({
            let (query, cancel) = (query.clone(), cancel.clone());
            async move { grid_query::execute_until(&table, &query, &cancel) }
        });
        let task = cx.spawn(async move |this, cx| {
            let answer = work.await;
            let _ = this.update(cx, |state, cx| state.query_done(id, answer, cx));
        });
        self.background.running = Some(Running { id, version, query, cancel, _task: task });
        cx.emit(GridEvent::Computing(Computing::Started));
    }

    fn next_job(&mut self) -> u64 {
        self.background.next = self.background.next.wrapping_add(1);
        self.background.next
    }

    /// Cancels the view query under way, if any.
    fn cancel_running(&mut self, cx: &mut Context<Self>) {
        if self.background.running.take().is_some() {
            cx.emit(GridEvent::Computing(Computing::Cancelled));
        }
    }

    /// A view query's answer from the background: kept and shown when
    /// it is still the one wanted, else dropped.
    fn query_done(
        &mut self,
        id: u64,
        answer: Result<Option<ViewResult>, SourceError>,
        cx: &mut Context<Self>,
    ) {
        let Some(running) = self.background.running.take_if(|running| running.id == id) else {
            return;
        };
        // A query that is refused shows no rows, as at once.
        let result = match answer {
            Ok(Some(result)) => result,
            Ok(None) => return cx.emit(GridEvent::Computing(Computing::Cancelled)),
            Err(_) => ViewResult::default(),
        };
        let wanted = running.query.same_as(&self.query)
            && self.source.keep(running.version, &running.query, Rc::new(result));
        let done = if wanted { Computing::Finished } else { Computing::Cancelled };
        cx.emit(GridEvent::Computing(done));
        // Shows the new rows, or starts the work for the rows wanted.
        self.changed(cx);
        if let Some((id, active)) = self.background.go_to.take_if(|_| wanted)
            && self.row_id(self.selection.active.row) == active
        {
            self.go_to_row(id, cx);
        }
    }

    /// Lays out a pivot of a big table in the background, then gives
    /// it to `done`. A pivot that waits is given way to with an error.
    pub(crate) fn pivot_in_background(
        &mut self,
        query: ViewQuery,
        done: PivotDone,
        cx: &mut Context<Self>,
    ) {
        self.drop_waiting_pivot(cx);
        let (id, version, table) =
            (self.next_job(), self.table().version(), self.source.snapshot());
        let work = cx.background_spawn({
            let query = query.clone();
            async move { PivotTable::new(&table, &query) }
        });
        let task = cx.spawn(async move |this, cx| {
            let laid = work.await;
            let _ = this.update(cx, |state, cx| state.pivot_done(id, laid, cx));
        });
        self.background.pivot = Some(PivotJob { id, version, query, done, _task: task });
        cx.emit(GridEvent::Computing(Computing::Started));
    }

    /// Gives a pivot that waits an error, for a newer one asked.
    pub(crate) fn drop_waiting_pivot(&mut self, cx: &mut Context<Self>) {
        if let Some(older) = self.background.pivot.take() {
            cx.emit(GridEvent::Computing(Computing::Cancelled));
            (older.done)(Err("a newer pivot was asked".to_owned()), cx);
        }
    }

    /// Starts the pivot under way again over the table as edited, if
    /// it was edited since the pivot started; lays it out at once if
    /// the table is no longer big.
    fn restart_pivot(&mut self, cx: &mut Context<Self>) {
        let (version, big) = (self.table().version(), self.is_big());
        let Some(job) = self.background.pivot.take_if(|job| job.version != version || !big) else {
            return;
        };
        cx.emit(GridEvent::Computing(Computing::Cancelled));
        if big {
            return self.pivot_in_background(job.query, job.done, cx);
        }
        let laid = PivotTable::new(self.table(), &job.query).map_err(|error| error.to_string());
        (job.done)(laid, cx);
    }

    /// A pivot's answer from the background: given to its caller when
    /// the table is as it was laid out over, else laid out again.
    fn pivot_done(
        &mut self,
        id: u64,
        laid: Result<PivotTable, SourceError>,
        cx: &mut Context<Self>,
    ) {
        let Some(job) = self.background.pivot.take_if(|job| job.id == id) else { return };
        if job.version != self.table().version() {
            cx.emit(GridEvent::Computing(Computing::Cancelled));
            return self.pivot_in_background(job.query, job.done, cx);
        }
        cx.emit(GridEvent::Computing(Computing::Finished));
        (job.done)(laid.map_err(|error| error.to_string()), cx);
        cx.notify();
    }
}
