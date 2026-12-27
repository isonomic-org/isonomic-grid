// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use grid_core::limits::MAX_PAINTED_CHARS;
use grid_core::{
    Change, ColumnFilter, ColumnId, ColumnSpec, Expansion, FilterContext, FilterTree, RowId, Table,
    ViewQuery,
};
use grid_formats::Align;
use grid_interact::{Cell, CellMarks, EditLog, Move, Selection, Ticket};
use grid_layout::Pins;
use grid_query::{MemorySource, ViewResult, ViewRow};
use ui::{Context, EventEmitter};

use crate::edit::Editing;
use crate::held::Held;

/// A column's starting width, in rems.
pub(crate) const COLUMN_REMS: f32 = grid_core::DEFAULT_WIDTH_REMS;
pub(crate) const UNDO_STEPS: usize = 200;

pub(crate) use crate::event::GridEvent;

/// One grid: its data, what it shows of it, and where the user is.
pub struct GridState {
    pub(crate) source: MemorySource,
    pub(crate) query: ViewQuery,
    /// The conditions set from column menus: per column at most a
    /// condition and a value list.
    pub(crate) column_filters: Vec<ColumnFilter>,
    /// Columns whose condition and value list keep rows either keeps.
    pub(crate) column_any: Vec<grid_core::ColumnId>,
    /// The view's filter changes, to undo and redo apart from edits.
    pub(crate) filter_history: crate::filter_undo::FilterHistory,
    /// A filter set as a whole, by the filter builder or a host. The
    /// query's filter is this and the column filters together.
    pub(crate) builder: Option<FilterTree>,
    /// The day, zone and week start relative dates are measured from,
    /// once the host has set them.
    pub(crate) filter_context: Option<FilterContext>,
    /// Visible columns, as indices into the source's schema.
    pub(crate) columns: Vec<usize>,
    /// Width of each visible column, in rems.
    pub(crate) widths: Vec<f32>,
    pub(crate) selection: Selection,
    /// What the selection is on, by ID.
    pub(crate) held: Held,
    pub(crate) editing: Option<Editing>,
    pub(crate) log: EditLog,
    pub(crate) scroll: (f64, f64),
    pub(crate) row_pins: Pins,
    pub(crate) column_pins: Pins,
    /// Cells the host made read-only, by row ID.
    pub(crate) locked: HashSet<(RowId, ColumnId)>,
    /// Flashes of changes from elsewhere, and pending and failed edits.
    pub(crate) marks: CellMarks,
    /// The host's clock, in milliseconds, as last given.
    pub(crate) now: u64,
    /// This view's changes the host has not taken yet.
    pub(crate) outbox: Vec<Change>,
    /// Changes from elsewhere waiting for the next frame.
    pub(crate) queue: crate::live_queue::Queue,
    /// The rows, when they are paged from a source and not held in
    /// the table.
    pub(crate) paged: Option<Box<crate::paged::Paged>>,
    /// Changes handed to the host to save and not answered yet.
    pub(crate) sent: HashMap<Ticket, Vec<Change>>,
    /// The rows as last drawn, for what is read without an update;
    /// unlike the source's cache, a trial query does not empty it.
    pub(crate) shown: Rc<ViewResult>,
    /// Levels of column groups drawn above the titles.
    pub(crate) column_groups: Vec<Vec<crate::ColumnGroup>>,
    /// Whether a row of filter controls shows under the titles.
    pub(crate) filter_row: bool,
    /// The pivot the grid is on, when it is.
    pub(crate) pivot: Option<Box<crate::pivot_rows::PivotRows>>,
    /// Whether the user may rename columns from their headers.
    pub(crate) renaming: bool,
    /// Whether the user may add, retype and delete columns.
    pub(crate) column_editing: bool,
    /// Rows the user hid and rows the host trimmed, by ID.
    pub(crate) hidden_rows: crate::hidden_rows::HiddenRows,
    /// The page shown, while the view shows pages.
    pub(crate) paging: crate::pagination::Paging,
    /// The rows' order, held while values change if the host asks.
    pub(crate) order: crate::live_order::HeldOrder,
    /// The app's rows the grid follows, if it is bound to some.
    pub(crate) bound: crate::bound::Bound,
    /// The first row and column the last frame showed scrolling.
    pub(crate) seen_first: Option<(usize, usize)>,
    /// A row and column to scroll to in the next frame.
    pub(crate) anchor: Option<(RowId, ColumnId)>,
    /// How much room the rows give their text.
    pub(crate) density: grid_core::Density,
    /// The rows' detail bands.
    pub(crate) details: crate::detail::Details,
    /// Queries of a big table worked out in the background.
    pub(crate) background: crate::background::Background,
    /// Rows selected as rows, and their column of boxes.
    pub(crate) row_checks: crate::row_checks::RowChecks,
    /// Whether the column of row numbers is drawn.
    pub(crate) row_numbers: bool,
    /// Flex factors set over the columns' own, and fitting to the width.
    pub(crate) sizing: crate::sizing::Sizing,
    /// Painters the host set, by column.
    pub(crate) painters: HashMap<ColumnId, crate::Painter>,
    /// Painters crates registered for columns.
    pub(crate) cell_painters: crate::cell_painter::Registered,
    /// Painters and editors registered by column type.
    pub(crate) by_type: crate::by_type::ByType,
    /// Images loaded by the host for image cells.
    pub(crate) images: crate::images::Images,
    pub(crate) sorting: crate::sorting::Sorting,
    /// The column types the grid knows, by ID.
    pub(crate) types: std::sync::Arc<grid_formats::TypeRegistry>,
}

impl EventEmitter<GridEvent> for GridState {}

impl GridState {
    /// A grid over a table: every column shown in the table's order,
    /// no filter or sort, the first cell active.
    ///
    /// The state needs no window: a host or a test drives it alone.
    ///
    /// ```
    /// use grid_core::{ColumnSpec, ColumnType, Table, Value};
    /// use grid_gpui::GridState;
    /// use ui::{AppContext as _, TestAppContext};
    ///
    /// let mut table = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
    /// for n in [3, 1, 2] {
    ///     table.push(&[Value::Int(n)]).unwrap();
    /// }
    /// let mut cx = TestAppContext::single();
    /// let state = cx.new(|cx| GridState::new(table, cx));
    /// state.update(&mut cx, |state, cx| {
    ///     state.sort_by(0, cx);
    ///     assert_eq!(state.cell_text(0, 0), "1");
    ///     // Edits are by text, as typed, and undone the same way.
    ///     state.set_cell_text(0, 0, "10", cx).unwrap();
    ///     assert_eq!(state.take_changes().len(), 1);
    ///     state.undo(cx);
    ///     assert_eq!(state.cell_text(0, 0), "1");
    /// });
    /// ```
    pub fn new(table: Table, _cx: &mut Context<Self>) -> Self {
        let columns: Vec<usize> = (0..table.specs().len()).collect();
        let mut state = Self {
            widths: table.specs().iter().map(grid_core::ColumnSpec::start_width).collect(),
            columns,
            types: Default::default(),
            source: MemorySource::new(table),
            query: ViewQuery::default(),
            column_filters: Vec::new(),
            column_any: Vec::new(),
            filter_history: Default::default(),
            builder: None,
            filter_context: None,
            selection: Selection::at(Cell::default()),
            held: Held::default(),
            editing: None,
            log: EditLog::new(UNDO_STEPS),
            scroll: (0.0, 0.0),
            row_pins: Pins::default(),
            column_pins: Pins::default(),
            locked: HashSet::new(),
            marks: CellMarks::default(),
            now: 0,
            outbox: Vec::new(),
            queue: Default::default(),
            paged: None,
            sent: HashMap::new(),
            column_groups: Vec::new(),
            filter_row: false,
            pivot: None,
            renaming: false,
            column_editing: false,
            hidden_rows: Default::default(),
            paging: Default::default(),
            order: Default::default(),
            bound: Default::default(),
            seen_first: None,
            anchor: None,
            density: grid_core::Density::Normal,
            details: Default::default(),
            background: Default::default(),
            row_checks: Default::default(),
            row_numbers: false,
            sizing: Default::default(),
            painters: HashMap::new(),
            cell_painters: HashMap::new(),
            by_type: Default::default(),
            images: Default::default(),
            sorting: Default::default(),
            shown: Rc::new(ViewResult::default()),
        };
        state.hold_selection();
        state
    }

    /// The data, as the user's edits and changes from elsewhere have
    /// left it.
    pub fn table(&self) -> &Table {
        self.source.table()
    }

    /// What the view shows: its filter, search, sort and grouping.
    pub fn query(&self) -> &ViewQuery {
        &self.query
    }

    /// The active cell and selected ranges, by view position.
    pub fn selection(&self) -> &Selection {
        &self.selection
    }

    /// Each visible column's width, in rems.
    pub fn widths(&self) -> &[f32] {
        &self.widths
    }

    /// How many columns are shown.
    pub fn column_count(&self) -> usize {
        self.columns.len()
    }

    /// The rows to show, in order. Cached until data or query change.
    /// While a big table's query is worked out in the background, the
    /// rows shown before it.
    pub fn result(&mut self) -> Rc<ViewResult> {
        let result = match self.waiting_result() {
            Some(result) => result,
            None => {
                let full = self.fresh_result();
                let full = self.held_order_of(full);
                self.page_of(full)
            }
        };
        self.shown = result.clone();
        result
    }

    /// How many rows are shown, group rows included.
    pub fn row_count(&mut self) -> usize {
        if let Some(paged) = &self.paged {
            return paged.rows.row_count();
        }
        self.result().rows.len()
    }

    pub(crate) fn spec(&self, column: usize) -> Option<&ColumnSpec> {
        self.table().specs().get(*self.columns.get(column)?)
    }

    /// Whether the view's filter, from a column's menu or the filter
    /// builder, tests a shown column.
    pub fn is_filtered(&self, column: usize) -> bool {
        let (Some(spec), Some(filter)) = (self.spec(column), self.query.filter.as_ref()) else {
            return false;
        };
        let mut tested = Vec::new();
        filter.columns(&mut tested);
        tested.contains(&spec.id)
    }

    /// Whether a column's cells read better right-aligned.
    pub fn is_numeric(&self, column: usize) -> bool {
        self.spec(column).is_some_and(|spec| self.types.resolve(spec).align == Align::End)
    }

    /// The text a cell shows: its value in the column's format, cut
    /// at the painted length. A group row shows its key and its row
    /// count in the first column, and in each column the query's
    /// aggregates over that column, named: "Sum 1,250 · Max 90".
    pub fn cell_text(&mut self, row: usize, column: usize) -> String {
        let write = self.shown_writer(column);
        let mut text = self.text_as(row, column, &write);
        if let Some(prefix) = self.row_prefix(row, column) {
            text = format!("{prefix}{text}");
        }
        if let Some(figures) = self.group_figures(row, column) {
            text = if text.is_empty() { figures } else { format!("{text}  {figures}") };
        }
        if let Some(cut) = grid_formats::painted_cut(&text, MAX_PAINTED_CHARS) {
            text.truncate(cut);
            text.push('…');
        }
        text
    }

    /// A cell's plain text: what the editor starts from and what a
    /// copy carries, whole, and it reads back to the same value.
    pub fn plain_text(&mut self, row: usize, column: usize) -> String {
        let write = self.plain_writer(column);
        self.text_as(row, column, &write)
    }

    /// The ID of the data row at a view row; `None` for a group row
    /// or past the end.
    pub fn row_id(&mut self, row: usize) -> Option<RowId> {
        if let Some(paged) = &self.paged {
            return paged.rows.row_id(row).or_else(|| paged.asks.held.id(row));
        }
        match self.result().rows.get(row) {
            Some(ViewRow::Data { id, .. }) => Some(*id),
            _ => None,
        }
    }

    pub(crate) fn changed(&mut self, cx: &mut Context<Self>) {
        let changes = grid_core::DataSource::changes(&mut self.source);
        self.write_bound(&changes);
        self.follow_schema(&changes, cx);
        self.follow_pages();
        self.marks.edited(&changes);
        self.outbox.extend(changes);
        self.start_background(cx);
        self.sync_paged(cx);
        self.flush_changes();
        self.forget_gone_rows();
        let rows = self.row_count();
        self.row_pins.leading = self.row_pins.leading.min(rows);
        self.row_pins.trailing = self.row_pins.trailing.min(rows - self.row_pins.leading);
        self.restore_selection();
        self.follow_edit();
        self.note_sort();
        cx.emit(GridEvent::Changed);
        cx.notify();
    }

    /// Replaces the view query. Its filter replaces the column
    /// filters and the built filter, and becomes the built filter. A
    /// query the data cannot answer, such as one naming a column the
    /// table lacks, is refused and the view keeps its query.
    pub fn set_query(&mut self, mut query: ViewQuery, cx: &mut Context<Self>) {
        query.sort = self.compose_sort(query.sort);
        if !self.answerable(&query, cx) {
            return;
        }
        self.builder = query.filter.clone().map(FilterTree::Filter);
        self.column_filters.clear();
        query.filter = self.with_rows_out(query.filter);
        self.query = query;
        self.changed(cx);
    }

    /// Groups the rows by these columns, outermost first, with every
    /// group open. No columns ungroups. Columns the table lacks are
    /// refused and the grouping stays as it was.
    pub fn group_by(&mut self, columns: Vec<ColumnId>, cx: &mut Context<Self>) {
        let query = ViewQuery { group_by: columns, expanded: Expansion::All, ..self.query.clone() };
        if !self.answerable(&query, cx) {
            return;
        }
        self.query = query;
        self.changed(cx);
    }

    /// Whether the data can answer a query; when it cannot, says why
    /// with [`GridEvent::Refused`].
    fn answerable(&mut self, query: &ViewQuery, cx: &mut Context<Self>) -> bool {
        let paged = self.paged.as_ref().map_or(Ok(()), |paged| paged.rows.check(query));
        match paged.and_then(|()| self.try_query(query)) {
            Ok(()) => true,
            Err(error) => {
                cx.emit(GridEvent::Refused(error.to_string()));
                false
            }
        }
    }

    /// Moves or extends the selection with the keyboard and returns
    /// the cell to bring into view.
    pub fn navigate(
        &mut self,
        step: Move,
        extend: bool,
        page: usize,
        cx: &mut Context<Self>,
    ) -> Cell {
        if self.page_step(step, extend, cx) {
            cx.emit(GridEvent::SelectionChanged);
            return self.selection.active;
        }
        let (rows, columns) = (self.row_count(), self.column_count());
        let to = self.selection.navigate(step, rows, columns, page, extend);
        self.hold_selection();
        cx.emit(GridEvent::SelectionChanged);
        cx.notify();
        to
    }

    /// A click on a cell: selects it, extends the last range to it
    /// (`extend`, as Shift does), or starts another range (`add`).
    pub fn click(&mut self, cell: Cell, extend: bool, add: bool, cx: &mut Context<Self>) {
        self.selection.click(cell, extend, add);
        self.hold_selection();
        cx.emit(GridEvent::SelectionChanged);
        cx.notify();
    }

    /// Extends the last selected range to a cell, as a drag does.
    pub fn drag_to(&mut self, cell: Cell, cx: &mut Context<Self>) {
        let before = self.selection.ranges.last().copied();
        self.selection.drag_to(cell);
        if self.selection.ranges.last().copied() != before {
            self.hold_selection();
            cx.emit(GridEvent::SelectionChanged);
            cx.notify();
        }
    }

    /// Selects the active cell's whole row, or its whole column.
    pub fn select_line(&mut self, row: bool, cx: &mut Context<Self>) {
        let (rows, columns) = (self.row_count(), self.column_count());
        if row {
            self.selection.select_row(columns);
        } else {
            self.selection.select_column(rows);
        }
        self.hold_selection();
        cx.emit(GridEvent::SelectionChanged);
        cx.notify();
    }

    /// Selects every cell; it stays all as rows come and go.
    pub fn select_all(&mut self, cx: &mut Context<Self>) {
        let (rows, columns) = (self.row_count(), self.column_count());
        self.selection.select_all(rows, columns);
        self.hold_selection();
        self.held.all = true;
        cx.emit(GridEvent::SelectionChanged);
        cx.notify();
    }

    /// Scrolls to an offset in pixels, horizontal then vertical.
    pub fn scroll_to(&mut self, x: f64, y: f64, cx: &mut Context<Self>) {
        let to = (x.max(0.0), y.max(0.0));
        if self.scroll != to {
            self.scroll = to;
            cx.notify();
        }
    }

    /// What this view changed in its data since the last call, oldest
    /// first: edits, pastes, fills, clears, rows added, deleted and
    /// moved, and undo and redo. Changes given to
    /// [`receive`](Self::receive) are not among them, since they came
    /// from elsewhere. A host that saves the data elsewhere calls this
    /// on [`GridEvent::Changed`] and writes what it gets.
    /// Changes taken this way are the host's to save without a ticket,
    /// so a cell's pending or failed mark from an earlier
    /// [`send_changes`](Self::send_changes) goes with them.
    pub fn take_changes(&mut self) -> Vec<Change> {
        let changes = self.drain_changes();
        self.marks.replaced(&changes);
        changes
    }

    /// What this view changed and has not handed over, taken.
    pub(crate) fn drain_changes(&mut self) -> Vec<Change> {
        self.flush_changes();
        std::mem::take(&mut self.outbox)
    }

    /// Moves this view's own changes from the source into the outbox,
    /// telling the marks which cells changed here since last sent.
    pub(crate) fn flush_changes(&mut self) {
        let changes = grid_core::DataSource::changes(&mut self.source);
        self.write_bound(&changes);
        self.marks.edited(&changes);
        self.outbox.extend(changes);
    }

    /// Whether there is a step to undo.
    pub fn can_undo(&self) -> bool {
        self.paged.as_ref().map_or_else(|| self.log.can_undo(), |paged| paged.log.can_undo())
    }

    /// Whether there is a step to redo.
    pub fn can_redo(&self) -> bool {
        self.paged.as_ref().map_or_else(|| self.log.can_redo(), |paged| paged.log.can_redo())
    }

    /// Takes back the last step. When the source refuses, as when a
    /// row it names was deleted elsewhere, it says so with a
    /// [`GridEvent::Refused`] and the step stays to try again. A paged
    /// source answers later; a refusal then puts the step back.
    pub fn undo(&mut self, cx: &mut Context<Self>) {
        let (done, version) = (self.step_paged(true, cx), self.table().version());
        match done.unwrap_or_else(|| self.log.undo(&mut self.source).map(|step| step.is_some())) {
            Ok(true) => self.changed(cx),
            Ok(false) => {}
            Err(error) => self.refused_step("undo", version, &error, cx),
        }
    }

    /// Makes the last undone step again; a refusal is reported as
    /// [`undo`](Self::undo)'s is.
    pub fn redo(&mut self, cx: &mut Context<Self>) {
        let (done, version) = (self.step_paged(false, cx), self.table().version());
        match done.unwrap_or_else(|| self.log.redo(&mut self.source).map(|step| step.is_some())) {
            Ok(true) => self.changed(cx),
            Ok(false) => {}
            Err(error) => self.refused_step("redo", version, &error, cx),
        }
    }
}
