// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A grid over rows that live elsewhere. The state asks the source
//! for the rows on screen, draws placeholders until they arrive, and
//! sends edits back through the same source.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use grid_core::{
    Capabilities, Change, ColumnSpec, Count, DataSource, Edit, FetchRequest, FilterTree, Page,
    PagedSource, RequestId, RowId, SourceError, Table, Value,
};
use grid_interact::{CellMarks, EditLog, Ticket};
use grid_query::{PagedConfig, PagedRows};
use ui::Context;

use crate::rows::MOST_ROWS;
use crate::state::{GridEvent, GridState, UNDO_STEPS};

/// The rows of a grid whose data is paged from a source.
pub(crate) struct Paged {
    pub(crate) rows: PagedRows,
    /// The pending marks of each batch the source has not answered.
    tickets: HashMap<RequestId, Ticket>,
    /// The last failure to load that was reported, so that a source
    /// that stays down is not reported again on every try.
    told: Option<String>,
    /// Why the source's columns were refused, said on the first poll.
    refused: Option<String>,
    /// Facets, finds and gathers asked of the source.
    pub(crate) asks: crate::paged_asks::Asks,
}

/// Sends edits to the paged source in the shape the edit log takes:
/// what the batch shows at once is what undo takes back.
struct Outbound<'a> {
    paged: &'a mut Paged,
    marks: &'a mut CellMarks,
}

impl DataSource for Outbound<'_> {
    fn schema(&self) -> &[ColumnSpec] {
        self.paged.rows.schema()
    }

    fn capabilities(&self) -> Capabilities {
        self.paged.rows.capabilities()
    }

    fn fetch(&mut self, _: &FetchRequest) -> Result<Page, SourceError> {
        Err(SourceError::Unsupported("fetching through the edit log"))
    }

    fn apply(&mut self, edits: &[Edit]) -> Result<Vec<Change>, SourceError> {
        let (id, shown) = self.paged.rows.send(edits)?;
        let old = |row: RowId, column: &grid_core::ColumnId| {
            let before = shown.iter().find_map(|change| match change {
                Change::Cell { row: at, column: c, old, .. } if *at == row && c == column => {
                    Some(old.clone())
                }
                _ => None,
            });
            before.unwrap_or(Value::Null)
        };
        let ticket = self.marks.send(edits, old);
        self.paged.tickets.insert(id, ticket);
        Ok(shown)
    }

    fn changes(&mut self) -> Vec<Change> {
        Vec::new()
    }
}

impl GridState {
    /// A grid over rows that live elsewhere, fetched as they come
    /// into view. Every column of the source is shown in its order.
    ///
    /// The source is asked for the rows on screen and a margin around
    /// them, and never waited for: rows not yet loaded draw as
    /// placeholders. The host calls [`poll_source`](Self::poll_source)
    /// when the source has answers. Filter, search and sort are run
    /// by the source; edits go to it and are pending until it
    /// answers.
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
        let rows = PagedRows::new(source, config);
        let asks = Default::default();
        let paged = Paged { rows, tickets: HashMap::new(), told: None, refused, asks };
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
    /// of edits puts the cells back, clears undo and says why with a
    /// [`GridEvent::Refused`]; so does a failure to load rows, once,
    /// and, on the first call, a source with more columns than the
    /// column limit, whose columns are not shown.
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
        let waiting = rows.is_loading() || rows.unsettled() > 0 || rows.is_asking();
        if polled.is_empty() {
            self.answered(answers, cx);
            return waiting;
        }
        if polled.loaded {
            paged.told = None;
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
            if let Some(ticket) = paged.tickets.remove(&settled.id) {
                // The cells are back as they were, so no mark stays.
                self.marks.settle(ticket, Ok(()));
            }
            if let Err(error) = &settled.outcome {
                refusals.push(format!("not saved: {error}"));
                // The steps name values the source never took.
                self.log = EditLog::new(UNDO_STEPS);
            }
        }
        self.marks.flash(&polled.changes, now);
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

    /// Sends edits to the paged source as one step of undo.
    pub(crate) fn send_paged(&mut self, edits: &[Edit]) -> Option<Result<(), SourceError>> {
        let paged = self.paged.as_deref_mut()?;
        let mut outbound = Outbound { paged, marks: &mut self.marks };
        let sent = self.log.apply(&mut outbound, edits).map(drop);
        if sent.is_ok() && edits.iter().any(Edit::is_structural) {
            // Rows come and go when the source says so, which no
            // step here can take back: undo starts again from here,
            // and never reaches past a row change to an older edit.
            self.log = EditLog::new(UNDO_STEPS);
        }
        Some(sent)
    }

    /// Undoes or redoes a step against the paged source.
    pub(crate) fn step_paged(&mut self, undo: bool) -> Option<Result<bool, SourceError>> {
        let paged = self.paged.as_deref_mut()?;
        let mut outbound = Outbound { paged, marks: &mut self.marks };
        let done = match undo {
            true => self.log.undo(&mut outbound),
            false => self.log.redo(&mut outbound),
        };
        Some(done.map(|step| step.is_some()))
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
            let loaded = (*top..=end).filter_map(|row| paged.rows.row_id(row));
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
        Some(self.paged.as_ref()?.rows.value(row, schema))
    }
}
