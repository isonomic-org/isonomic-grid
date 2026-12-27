// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A grid over rows that live elsewhere. The state asks the source
//! for the rows on screen, draws placeholders until they arrive, and
//! sends edits back through the same source.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use grid_core::{
    Change, Count, Edit, FilterTree, PagedSource, RequestId, RowId, SourceError, Table, Value,
};
use grid_interact::{CellMarks, Ticket};
use grid_query::{PagedConfig, PagedRows};
use ui::Context;

use crate::paged_undo::PagedLog;
use crate::rows::MOST_ROWS;
use crate::state::{GridEvent, GridState};

/// The rows of a grid whose data is paged from a source.
pub(crate) struct Paged {
    pub(crate) rows: PagedRows,
    /// The pending marks of each batch the source has not answered.
    tickets: HashMap<RequestId, Ticket>,
    /// The last failure to load that was reported, so that a source
    /// that stays down is not reported again on every try.
    pub(crate) told: Option<String>,
    /// How many polls in a row brought failures to load, since rows
    /// last arrived.
    pub(crate) attempts: u32,
    /// A person asked again and the answer has not come.
    pub(crate) retrying: bool,
    /// Why the source's columns were refused, said on the first poll.
    refused: Option<String>,
    /// Undo and redo, by what the source took.
    pub(crate) log: PagedLog,
    /// Facets, finds and gathers asked of the source.
    pub(crate) asks: crate::paged_asks::Asks,
    /// The rows of groups whose boxes were drawn or pressed.
    pub(crate) group_rows: crate::paged_group_checks::GroupRows,
}

impl Paged {
    /// Sends a batch to the source and marks its cells pending.
    /// Returns the batch's ID and the cells it shows at once.
    pub(crate) fn send(
        &mut self,
        marks: &mut CellMarks,
        edits: &[Edit],
    ) -> Result<(RequestId, Vec<Change>), SourceError> {
        self.send_known(marks, edits, &HashMap::new())
    }

    /// Like [`send`](Self::send), and cells of rows not loaded may be
    /// set when what they hold is known: from rows fetched for this
    /// edit, or, for undo, from what the step set them to, by row and
    /// the column's place in the schema.
    pub(crate) fn send_known(
        &mut self,
        marks: &mut CellMarks,
        edits: &[Edit],
        known: &HashMap<(RowId, usize), Value>,
    ) -> Result<(RequestId, Vec<Change>), SourceError> {
        let held = &self.asks.held;
        let known = |row: RowId, schema: usize| {
            held.value_of(row, schema).or_else(|| known.get(&(row, schema)).cloned())
        };
        let (id, shown) = self.rows.send_known(edits, &known)?;
        let old = |row: RowId, column: &grid_core::ColumnId| {
            let before = shown.iter().find_map(|change| match change {
                Change::Cell { row: at, column: c, old, .. } if *at == row && c == column => {
                    Some(old.clone())
                }
                _ => None,
            });
            before.unwrap_or(Value::Null)
        };
        let ticket = marks.send(edits, old);
        self.tickets.insert(id, ticket);
        Ok((id, shown))
    }
}

impl GridState {
    /// A grid over rows that live elsewhere, fetched as they come
    /// into view. Every column of the source is shown in its order.
    ///
    /// The source is asked for the rows on screen and a margin around
    /// them, and never waited for: rows not yet loaded draw as
    /// placeholders. The host calls [`poll_source`](Self::poll_source)
    /// when the source has answers. Filter, search, sort, grouping and
    /// aggregates are run by the source, and a group's rows are
    /// fetched when it is opened; edits go to it and are pending
    /// until it answers.
    ///
    /// ```
    /// use grid_core::{ColumnSpec, ColumnType, Table, Value};
    /// use grid_gpui::GridState;
    /// use grid_query::{DelayedSource, MemorySource};
    /// use ui::{AppContext as _, TestAppContext};
    ///
    /// let mut table = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
    /// table.push(&[Value::Int(7)]).unwrap();
    /// // A source that answers 50 ms after it is asked, on a clock the
    /// // example moves.
    /// let source = DelayedSource::new(MemorySource::new(table), 50);
    /// let mut cx = TestAppContext::single();
    /// let state = cx.new(|cx| GridState::paged(Box::new(source.clone()), cx));
    /// state.update(&mut cx, |state, cx| {
    ///     state.poll_source(0, cx); // asks for the first rows
    ///     assert!(!state.is_row_loaded(0));
    ///     source.advance(50);
    ///     state.poll_source(50, cx);
    ///     assert!(state.is_row_loaded(0));
    ///     assert_eq!(state.cell_text(0, 0), "7");
    /// });
    /// ```
    pub fn paged(source: Box<dyn PagedSource>, cx: &mut Context<Self>) -> Self {
        Self::paged_with(source, PagedConfig::default(), cx)
    }

    /// Like [`paged`](Self::paged), with the block size, the margin
    /// and the cache's budget given.
    pub fn paged_with(
        source: Box<dyn PagedSource>,
        config: PagedConfig,
        cx: &mut Context<Self>,
    ) -> Self {
        // The table stays empty: it carries the columns, so that
        // everything that reads the schema reads the source's. A
        // schema past the column limit is refused, not cut: no column
        // is shown, and the first poll says why.
        let (table, refused) = match Table::try_new(source.schema().to_vec()) {
            Ok(table) => (table, None),
            Err(error) => {
                (Table::new(Vec::new()), Some(format!("could not show the columns: {error}")))
            }
        };
        let mut state = Self::new(table, cx);
        let mut rows = PagedRows::new(source, config);
        // A refused cell shows what was refused, marked, until put back.
        rows.hold_refused(true);
        let log = PagedLog::default();
        let asks = Default::default();
        let paged = Paged {
            rows,
            tickets: HashMap::new(),
            told: None,
            attempts: 0,
            retrying: false,
            refused,
            log,
            asks,
            group_rows: Default::default(),
        };
        state.paged = Some(Box::new(paged));
        state
    }

    /// Whether the rows are paged from a source, not held in memory.
    pub fn is_paged(&self) -> bool {
        self.paged.is_some()
    }

    /// What is known of how many rows there are. A grid over a table
    /// always knows; a paged source may know only a lower bound, or
    /// nothing until its first page arrives.
    pub fn row_total(&mut self) -> Count {
        match &self.paged {
            Some(paged) => paged.rows.count(),
            None => Count::Exact(self.row_count()),
        }
    }

    /// Whether the row at a view position has its data. Always true
    /// for a table's rows; a paged row that is not loaded is drawn as
    /// a placeholder and has no ID.
    pub fn is_row_loaded(&mut self, row: usize) -> bool {
        match &self.paged {
            Some(paged) => paged.rows.row(row).is_some(),
            None => row < self.row_count(),
        }
    }

    /// Whether rows have been asked of the source and not arrived.
    pub fn is_loading(&self) -> bool {
        self.paged.as_ref().is_some_and(|paged| paged.rows.is_loading())
    }

    /// Takes in what the paged source has answered: rows that
    /// arrived, edits it took or refused, and changes others made,
    /// which flash from `now`, the host's clock in milliseconds. The
    /// host calls this when its source has something. A refused batch
    /// of edits says why with a [`GridEvent::Refused`]: its cells stay
    /// on the values refused, marked failed with the source's reason,
    /// until [`dismiss_failure`](Self::dismiss_failure) puts back what
    /// the source holds, or the cell is typed again or given a value
    /// by the source; rows it would have added, deleted or moved were
    /// never shown. A refused undo or redo puts its step back where it
    /// was. A failure to load rows is said once, and, on the first
    /// call, a source with more columns than the column limit, whose
    /// columns are not shown.
    ///
    /// Says whether the source still owes an answer, so the host
    /// knows to call again.
    pub fn poll_source(&mut self, now: u64, cx: &mut Context<Self>) -> bool {
        self.now = self.now.max(now);
        let Some(paged) = &mut self.paged else { return false };
        if let Some(why) = paged.refused.take() {
            cx.emit(GridEvent::Refused(why));
        }
        let mut polled = paged.rows.poll(now);
        let answers = std::mem::take(&mut polled.answers);
        let rows = &paged.rows;
        let due = rows.subscription_due().is_some();
        let waiting = rows.is_loading() || rows.unsettled() > 0 || rows.is_asking() || due;
        if polled.is_empty() {
            self.answered(answers, cx);
            return waiting;
        }
        if polled.loaded || !polled.errors.is_empty() {
            paged.retrying = false;
        }
        if polled.loaded {
            paged.told = None;
            paged.attempts = 0;
        }
        if !polled.errors.is_empty() {
            paged.attempts = paged.attempts.saturating_add(1);
        }
        let mut refusals = Vec::new();
        for error in &polled.errors {
            let why = error.to_string();
            if paged.told.as_ref() != Some(&why) {
                refusals.push(format!("could not load rows: {why}"));
                paged.told = Some(why);
            }
        }
        for settled in &polled.settled {
            let outcome = settled.outcome.as_ref().map(drop).map_err(ToString::to_string);
            if let Some(ticket) = paged.tickets.remove(&settled.id) {
                // The rows put back values themselves: what the marks
                // would have the view write is not needed.
                drop(self.marks.settle(ticket, outcome));
            }
            let taken = settled.outcome.as_deref().map_err(drop);
            let step = paged.log.answered(settled.id, taken, &settled.shown);
            if let Err(error) = &settled.outcome {
                let what = match step {
                    Some(true) => "could not undo",
                    Some(false) => "could not redo",
                    None => "not saved",
                };
                refusals.push(format!("{what}: {error}"));
            }
            for change in settled.outcome.iter().flatten() {
                if let Change::Deleted { row, .. } = change {
                    self.marks.forget(*row);
                }
            }
        }
        // A failure whose cell the rows no longer hold, as when the
        // source gave it a value, goes.
        for (row, column) in self.marks.failed_cells() {
            if !paged.rows.is_held(row, &column) {
                drop(self.marks.dismiss(row, &column));
            }
        }
        self.marks.flash(&polled.changes, now);
        // A row edited, added or deleted may have moved between groups.
        if !polled.changes.is_empty() || polled.settled.iter().any(|done| done.outcome.is_ok()) {
            self.forget_group_rows();
        }
        // An edit whose row the source deleted is gone with it, loaded
        // or not.
        let taken = polled.settled.iter().filter_map(|settled| settled.outcome.as_ref().ok());
        let deleted = polled.changes.iter().chain(taken.flatten()).any(|change| {
            matches!(change, Change::Deleted { row, .. }
                if self.editing.as_ref().is_some_and(|editing| editing.row == Some(*row)))
        });
        if deleted {
            self.editing = None;
        }
        for refusal in refusals {
            cx.emit(GridEvent::Refused(refusal));
        }
        self.changed(cx);
        self.answered(answers, cx);
        waiting
    }

    /// Subscribes the paged source to the rows on screen and a margin,
    /// not the whole result, once scrolling has settled for
    /// `config.settle_ms` on the host's clock; with `None`, to none,
    /// the default. The window is subscribed to again when scrolling
    /// settles elsewhere, and a new query's subscription is asked only
    /// after the old one is cancelled. A source that cannot push says
    /// so and the rows are fetched as before. Changes the source
    /// pushes arrive with [`poll_source`](Self::poll_source), which
    /// says there is more to poll while a subscription is due
    /// ([`subscription_due`](Self::subscription_due)).
    pub fn set_subscription(&mut self, config: Option<grid_query::SubscribeConfig>) {
        if let Some(paged) = &mut self.paged {
            paged.rows.set_subscription(config);
        }
    }

    /// Pauses the subscription, as while the grid is hidden or not
    /// focused by the host's choice, or lets it go on.
    pub fn pause_subscription(&mut self, paused: bool) {
        if let Some(paged) = &mut self.paged {
            paged.rows.pause_subscription(paused);
        }
    }

    /// When, on the host's clock, [`poll_source`](Self::poll_source)
    /// would ask a subscription that is due.
    pub fn subscription_due(&self) -> Option<u64> {
        self.paged.as_ref()?.rows.subscription_due()
    }

    /// The rows the source has taken a subscription for, by position.
    pub fn subscribed_rows(&self) -> Option<Range<usize>> {
        self.paged.as_ref()?.rows.subscribed()
    }

    /// Fetches the rows again, as after a change the source did not
    /// report. The rows on screen stay until the new ones arrive.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        if let Some(paged) = &mut self.paged {
            paged.rows.reload();
            cx.notify();
        }
    }

    /// Says which rows the view is drawing, so they are fetched.
    pub(crate) fn show_rows(&mut self, rows: Range<usize>) {
        if let Some(paged) = &mut self.paged {
            paged.rows.set_pins(self.row_pins.leading, self.row_pins.trailing);
            paged.rows.show(rows, self.now);
        }
    }

    /// Changes whenever the cells' values may have.
    pub(crate) fn data_version(&self) -> u64 {
        match &self.paged {
            Some(paged) => paged.rows.version(),
            None => self.table().version(),
        }
    }

    /// Hands the view's query to the paged source. One it cannot run
    /// is refused, and the view goes back to the query it has.
    pub(crate) fn sync_paged(&mut self, cx: &mut Context<Self>) {
        let Some(paged) = &mut self.paged else { return };
        if let Err(error) = paged.rows.set_query(self.query.clone()) {
            let kept = paged.rows.query().clone();
            if kept.filter != self.query.filter {
                // The menus show the filter the view still has.
                self.builder = kept.filter.clone().map(FilterTree::Filter);
                self.column_filters.clear();
            }
            self.query = kept;
            cx.emit(GridEvent::Refused(error.to_string()));
        }
    }

    /// The loaded rows within spans of view rows, in order, by ID.
    /// Looks at no more rows than one action may take.
    pub(crate) fn loaded_rows(&self, spans: &[(usize, usize)]) -> Option<Vec<RowId>> {
        let paged = self.paged.as_ref()?;
        let last = paged.rows.row_count().checked_sub(1);
        let mut seen = HashSet::new();
        let mut rows: Vec<RowId> = Vec::new();
        for (top, bottom) in spans {
            let end = (*bottom).min(last?).min(top.saturating_add(MOST_ROWS));
            let id = |row| paged.rows.row_id(row).or_else(|| paged.asks.held.id(row));
            let loaded = (*top..=end).filter_map(id);
            rows.extend(loaded.filter(|id| seen.insert(*id)));
        }
        Some(rows)
    }

    /// Whether every row of the paged query is loaded, so that a row
    /// not among them is known not to be in it. False until the
    /// source has answered the query with an exact count, and while
    /// any of its rows waits to be fetched again after a reload.
    pub(crate) fn paged_has_all(&self) -> bool {
        let Some(paged) = &self.paged else { return false };
        let rows = &paged.rows;
        match rows.count() {
            Count::Exact(total) => {
                total <= rows.cached_rows() && (0..total).all(|row| rows.is_fresh(row))
            }
            _ => false,
        }
    }

    /// Where a row is on screen in a paged grid; the inner `None` is
    /// a row not loaded.
    pub(crate) fn paged_position(&self, id: RowId) -> Option<Option<usize>> {
        Some(self.paged.as_ref()?.rows.position_of(id))
    }

    /// A loaded cell's value in a paged grid, by view row and the
    /// column's place in the schema; the inner `None` is a row not
    /// loaded.
    pub(crate) fn paged_value(&self, row: usize, schema: usize) -> Option<Option<&Value>> {
        let paged = self.paged.as_ref()?;
        Some(paged.rows.value(row, schema).or_else(|| paged.asks.held.value(row, schema)))
    }
}
