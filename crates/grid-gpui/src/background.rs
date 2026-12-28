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

/// How many times edits start a query's work again before it is let
/// end over the table it began with.
const MOST_RESTARTS: u32 = 2;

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
    /// Counts the changes of query or data the grid has been told of;
    /// the view query under way is the one wanted while it carries the
    /// count.
    generation: u64,
    /// The query the rows shown were worked out for, which their group
    /// rows' keys and figures are read by.
    shown_query: ViewQuery,
}

impl Default for Background {
    fn default() -> Self {
        Self {
            rows: Some(BACKGROUND_ROWS),
            running: None,
            pivot: None,
            next: 0,
            generation: 0,
            shown_query: ViewQuery::default(),
        }
    }
}

/// A view query under way: over which version of the table, and the
/// flag that stops it. Dropping it stops it.
struct Running {
    id: u64,
    generation: u64,
    version: u64,
    /// How many times edits have started this query's work again
    /// before it ended.
    restarts: u32,
    /// Edits came after it began, which it is let run over: its rows
    /// are shown in step with the table, and the work starts again.
    behind: bool,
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
    /// background, for what must find rows in them now: a saved view's
    /// selection, or a row just added, made active to type in.
    pub(crate) fn rows_now(&mut self, cx: &mut Context<Self>) {
        if self.waiting_result().is_some() {
            self.cancel_running(cx);
        }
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
            _ => false,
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

    /// How far the query worked out in the background has got: its
    /// stage and the fraction done. `None` when no query is under way,
    /// or for a pivot, which says neither.
    pub fn computing_progress(&self) -> Option<grid_query::Progress> {
        self.background.running.as_ref()?.cancel.progress()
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
    /// shown last. `None` when the result is to be had at once. Until
    /// the grid is told of a change, the work under way stays the one
    /// wanted, even over an older version of the table: an edit starts
    /// it again, and one refused (rolled back) is noticed when it ends.
    /// Called on every read of the rows, so it compares counts only.
    pub(crate) fn waiting_result(&self) -> Option<Rc<ViewResult>> {
        self.is_waiting().then(|| self.shown.clone())
    }

    fn is_waiting(&self) -> bool {
        let generation = self.background.generation;
        self.background.running.as_ref().is_some_and(|running| running.generation == generation)
    }

    /// The rows for the query as it is, worked out now or from the
    /// cache; the query they are for is noted when they are new.
    pub(crate) fn fresh_result(&mut self) -> Rc<ViewResult> {
        let result =
            self.source.view(&self.query).unwrap_or_else(|_| Rc::new(ViewResult::default()));
        if !Rc::ptr_eq(&result, &self.shown) && self.paged.is_none() {
            self.background.shown_query = self.query.clone();
        }
        result
    }

    /// The query the rows shown are for: while a big table's rows are
    /// worked out, the older one, by which their group rows read.
    pub(crate) fn shown_query(&self) -> &ViewQuery {
        if self.is_waiting() { &self.background.shown_query } else { &self.query }
    }

    /// Says that a step of undo or redo was refused, and starts the
    /// work for the table as it is ([`after_refused`](Self::after_refused)).
    pub(crate) fn refused_step(
        &mut self,
        what: &str,
        version: u64,
        error: &SourceError,
        cx: &mut Context<Self>,
    ) {
        self.after_refused(version, cx);
        cx.emit(GridEvent::Refused(format!("could not {what}: {error}")));
    }

    /// Whether a group or tree row is open as the query's expansion has
    /// it, which the rows shown may not show yet while a big table's
    /// rows are worked out. `None` over a paged source or for a row
    /// that opens nothing.
    pub(crate) fn open_by_query(&mut self, row: usize) -> Option<bool> {
        if self.paged.is_some() {
            return None;
        }
        let path = match self.tree_path(row) {
            Some((path, _)) => path,
            None => match self.result().rows.get(row)? {
                ViewRow::Group { path, .. } => path.clone(),
                _ => return None,
            },
        };
        Some(grid_core::OpenGroups::new(&self.query.expanded).is_open(&path))
    }

    /// After an edit the table refused, which may have moved its
    /// version on in rolling back, starts the work for the table as it
    /// is, so the rows are not worked out on the window's thread.
    pub(crate) fn after_refused(&mut self, version: u64, cx: &mut Context<Self>) {
        if self.is_big() && self.table().version() != version {
            self.start_background(cx);
            cx.notify();
        }
    }

    /// Whether the data can answer a query. A big table is asked
    /// without running the query.
    pub(crate) fn try_query(&mut self, query: &ViewQuery) -> Result<(), SourceError> {
        if let Some(filter) = &query.filter {
            self.types.check_filter(filter, self.table().specs())?;
        }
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
        self.background.generation = self.background.generation.wrapping_add(1);
        let (version, generation) = (self.table().version(), self.background.generation);
        if !self.is_big() || self.source.cached(&self.query).is_some() {
            self.cancel_running(cx);
            return;
        }
        if let Some(running) = &mut self.background.running
            && running.query.same_as(&self.query)
            && (running.version == version || running.restarts >= MOST_RESTARTS)
        {
            // Edits faster than the work would start it again for good:
            // past a few restarts it ends over the table it began with.
            running.behind |= running.version != version;
            running.generation = generation;
            self.rebase_shown();
            return;
        }
        let restarts = match &self.background.running {
            Some(running) if running.query.same_as(&self.query) => running.restarts + 1,
            _ => 0,
        };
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
        let running = Running {
            id,
            generation,
            version,
            restarts,
            behind: false,
            query,
            cancel,
            _task: task,
        };
        self.background.running = Some(running);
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
            Ok(None) => {
                cx.emit(GridEvent::Computing(Computing::Cancelled));
                self.start_background(cx);
                return cx.notify();
            }
            Err(_) => ViewResult::default(),
        };
        // Run over a table edited since: its rows are shown, in step
        // with the table as it is, and the work starts again for it.
        if running.behind
            && running.version != self.table().version()
            && running.query.same_as(&self.query)
        {
            self.shown = Rc::new(result);
            self.background.shown_query = running.query.clone();
            self.rebase_shown();
            // As any new rows: the selection kept by row ID, pins kept
            // within the rows, `Changed`, and the work started again;
            // then this run is said to have finished.
            self.changed(cx);
            return cx.emit(GridEvent::Computing(Computing::Finished));
        }
        let wanted = running.query.same_as(&self.query)
            && self.source.keep(running.version, &running.query, Rc::new(result));
        let done = if wanted { Computing::Finished } else { Computing::Cancelled };
        cx.emit(GridEvent::Computing(done));
        // Shows the new rows, or starts the work for the rows wanted.
        self.changed(cx);
    }

    /// Lays out a pivot of a big table in the background, then gives
    /// it to `done`. A pivot that waits is given way to with an error.
    pub(crate) fn pivot_in_background(
        &mut self,
        query: ViewQuery,
        done: PivotDone,
        cx: &mut Context<Self>,
    ) {
        // The older is told after the newer is in its place, so a pivot
        // asked from its `done` takes the place in turn.
        let older = self.background.pivot.take();
        if older.is_some() {
            cx.emit(GridEvent::Computing(Computing::Cancelled));
        }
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
        if let Some(older) = older {
            (older.done)(Err("a newer pivot was asked".to_owned()), cx);
        }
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
