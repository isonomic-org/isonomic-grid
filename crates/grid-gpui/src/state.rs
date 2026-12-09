// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use grid_core::limits::MAX_PAINTED_CHARS;
use grid_core::{
    Change, ColumnFilter, ColumnId, ColumnSpec, ColumnType, Direction, Expansion, FilterContext,
    FilterTree, RowId, SortKey, Table, ViewQuery,
};
use grid_formats::{display_value, format_value};
use grid_interact::{Cell, CellMarks, EditLog, Move, Selection, Ticket};
use grid_layout::Pins;
use grid_query::{MemorySource, ViewResult, ViewRow};
use ui::{Context, EventEmitter};

use crate::edit::Editing;
use crate::held::Held;

/// A column's starting width, in rems.
pub(crate) const COLUMN_REMS: f32 = 10.0;
/// The narrowest a column can be dragged, in rems.
pub(crate) const MIN_COLUMN_REMS: f32 = 2.0;
/// The widest a column can be set or restored, in rems.
pub(crate) const MAX_COLUMN_REMS: f32 = 500.0;
pub(crate) const UNDO_STEPS: usize = 200;

/// What a [`GridState`] tells its observers. More events may come in
/// later versions, so a host's match ends with a wildcard.
///
/// ```compile_fail,E0004
/// fn name(event: &grid_gpui::GridEvent) -> &'static str {
///     use grid_gpui::GridEvent::*;
///     match event {
///         Changed => "changed",
///         SelectionChanged => "selection",
///         ColumnsChanged => "columns",
///         Refused(_) => "refused",
///         Notice(_) => "notice",
///     }
/// }
/// ```
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum GridEvent {
    /// The rows shown changed: an edit, or a new query.
    Changed,
    /// The active cell or the selected ranges changed.
    SelectionChanged,
    /// Columns were moved, hidden, shown, resized or pinned, or a saved
    /// view was restored: what [`GridState::view_state`] saves outside
    /// the query changed.
    ColumnsChanged,
    /// A paste, an edit or a query was refused, and why. Nothing was
    /// changed.
    Refused(String),
    /// Something the user should know about an action that went
    /// ahead, such as rows left out of a copy at the limit.
    Notice(String),
    /// A figure of a pivot was activated (Enter, F2 or a double click
    /// on it): its row group's and column's keys and the flat query
    /// whose rows make it, for the host to show.
    DrillThrough(Box<crate::DrillThrough>),
    /// Work on the rows of a big table started, finished or was
    /// cancelled in the background ([`GridState::is_computing`]).
    Computing(crate::Computing),
}

/// One grid: its data, what it shows of it, and where the user is.
pub struct GridState {
    pub(crate) source: MemorySource,
    pub(crate) query: ViewQuery,
    /// The conditions set from column menus, one per column at most.
    pub(crate) column_filters: Vec<ColumnFilter>,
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
    /// The pivot the grid is on, when it is.
    pub(crate) pivot: Option<Box<crate::pivot_rows::PivotRows>>,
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
}

impl EventEmitter<GridEvent> for GridState {}

impl GridState {
    /// A grid over a table: every column shown in the table's order,
    /// no filter or sort, the first cell active.
    pub fn new(table: Table, _cx: &mut Context<Self>) -> Self {
        let columns: Vec<usize> = (0..table.specs().len()).collect();
        let mut state = Self {
            widths: vec![COLUMN_REMS; columns.len()],
            columns,
            source: MemorySource::new(table),
            query: ViewQuery::default(),
            column_filters: Vec::new(),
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
            paged: None,
            sent: HashMap::new(),
            column_groups: Vec::new(),
            pivot: None,
            seen_first: None,
            anchor: None,
            density: grid_core::Density::Normal,
            details: Default::default(),
            background: Default::default(),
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
        let result = self.waiting_result().unwrap_or_else(|| {
            self.source.view(&self.query).unwrap_or_else(|_| Rc::new(ViewResult::default()))
        });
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

    /// A column's title, with an arrow when the view sorts by it and a
    /// dot when the view's filter tests it.
    pub fn header_text(&self, column: usize) -> String {
        let Some(spec) = self.spec(column) else { return String::new() };
        let mut text = match self.sorted(column) {
            Some(Direction::Ascending) => format!("{} ↑", spec.title),
            Some(Direction::Descending) => format!("{} ↓", spec.title),
            None => spec.title.clone(),
        };
        if self.is_filtered(column) {
            text.push_str(" •");
        }
        text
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
        self.spec(column).is_some_and(|spec| {
            spec.ty.is_numeric() || matches!(spec.ty, ColumnType::Date | ColumnType::DateTime)
        })
    }

    /// The text a cell shows: its value in the column's format, cut
    /// at the painted length. A group row shows its key and its row
    /// count in the first column, and in each column the query's
    /// aggregates over that column, named: "Sum 1,250 · Max 90".
    pub fn cell_text(&mut self, row: usize, column: usize) -> String {
        let mut text = self.text_as(row, column, display_value);
        if self.is_tree_column(row, column)
            && let Some(prefix) = self.tree_prefix(row)
        {
            text = format!("{prefix}{text}");
        }
        if let Some(figures) = self.group_figures(row, column) {
            text = if text.is_empty() { figures } else { format!("{text}  {figures}") };
        }
        if let Some((cut, _)) = text.char_indices().nth(MAX_PAINTED_CHARS) {
            text.truncate(cut);
            text.push('…');
        }
        text
    }

    /// A cell's plain text: what the editor starts from and what a
    /// copy carries, whole, and it reads back to the same value.
    pub fn plain_text(&mut self, row: usize, column: usize) -> String {
        self.text_as(row, column, format_value)
    }

    /// The ID of the data row at a view row; `None` for a group row
    /// or past the end.
    pub fn row_id(&mut self, row: usize) -> Option<RowId> {
        if let Some(paged) = &self.paged {
            return paged.rows.row_id(row);
        }
        match self.result().rows.get(row) {
            Some(ViewRow::Data { id, .. }) => Some(*id),
            _ => None,
        }
    }

    pub(crate) fn changed(&mut self, cx: &mut Context<Self>) {
        self.start_background(cx);
        self.sync_paged(cx);
        self.flush_changes();
        let rows = self.row_count();
        self.row_pins.leading = self.row_pins.leading.min(rows);
        self.row_pins.trailing = self.row_pins.trailing.min(rows - self.row_pins.leading);
        self.restore_selection();
        self.follow_edit();
        cx.emit(GridEvent::Changed);
        cx.notify();
    }

    /// Replaces the view query. Its filter replaces the column
    /// filters and the built filter, and becomes the built filter. A
    /// query the data cannot answer, such as one naming a column the
    /// table lacks, is refused and the view keeps its query.
    pub fn set_query(&mut self, mut query: ViewQuery, cx: &mut Context<Self>) {
        query.sort = self.totals_last(query.sort);
        if !self.answerable(&query, cx) {
            return;
        }
        self.builder = query.filter.clone().map(FilterTree::Filter);
        self.column_filters.clear();
        self.query = query;
        self.changed(cx);
    }

    /// A header click: sort ascending, then descending, then not.
    pub fn sort_by(&mut self, column: usize, cx: &mut Context<Self>) {
        let Some(id) = self.spec(column).map(|spec| spec.id.clone()) else { return };
        let current = self.query.sort.iter().find(|key| key.column == id).map(|key| key.direction);
        self.query.sort = match current {
            None => vec![SortKey { column: id, direction: Direction::Ascending }],
            Some(Direction::Ascending) => {
                vec![SortKey { column: id, direction: Direction::Descending }]
            }
            Some(Direction::Descending) => Vec::new(),
        };
        let sort = std::mem::take(&mut self.query.sort);
        self.query.sort = self.totals_last(sort);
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

    /// Sets a visible column's width in rems, between the narrowest
    /// and the widest a column can be. Unknown columns and widths that are not numbers are
    /// ignored.
    pub fn set_width(&mut self, column: usize, rems: f32, cx: &mut Context<Self>) {
        let Some(width) = self.widths.get_mut(column) else { return };
        if !rems.is_finite() {
            return;
        }
        let rems = rems.clamp(MIN_COLUMN_REMS, MAX_COLUMN_REMS);
        if *width != rems {
            *width = rems;
            cx.emit(GridEvent::ColumnsChanged);
            cx.notify();
        }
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
        let done = self.step_paged(true, cx);
        match done.unwrap_or_else(|| self.log.undo(&mut self.source).map(|step| step.is_some())) {
            Ok(true) => self.changed(cx),
            Ok(false) => {}
            Err(error) => cx.emit(GridEvent::Refused(format!("could not undo: {error}"))),
        }
    }

    /// Makes the last undone step again; a refusal is reported as
    /// [`undo`](Self::undo)'s is.
    pub fn redo(&mut self, cx: &mut Context<Self>) {
        let done = self.step_paged(false, cx);
        match done.unwrap_or_else(|| self.log.redo(&mut self.source).map(|step| step.is_some())) {
            Ok(true) => self.changed(cx),
            Ok(false) => {}
            Err(error) => cx.emit(GridEvent::Refused(format!("could not redo: {error}"))),
        }
    }
}
