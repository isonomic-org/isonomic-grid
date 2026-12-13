// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Adding, deleting and moving rows, and filling cells from the ones
//! selected. Each is one step of undo.

use std::collections::HashSet;

use grid_core::{Edit, RowId, Value};
use grid_interact::{Cell, CellRange, continue_series};
use grid_query::ViewRow;
use ui::Context;

use crate::edit::MOST_CELLS;
use crate::state::{GridEvent, GridState};

/// The most rows one delete or one move may take.
pub const MOST_ROWS: usize = 100_000;

/// Why a read-only table refuses an action on its rows.
pub(crate) const READ_ONLY: &str = "the table is read-only";

impl GridState {
    /// The data rows the selection touches, in view order, by ID.
    /// The rows selected as rows come first: when any is, they are
    /// the rows taken.
    pub fn selected_rows(&mut self) -> Vec<RowId> {
        if let Some(rows) = self.checked_rows() {
            return rows;
        }
        let result = self.result();
        let mut seen = HashSet::new();
        let mut rows = Vec::new();
        let mut spans: Vec<(usize, usize)> =
            self.selection.ranges.iter().map(CellRange::rows).collect();
        if spans.is_empty() {
            spans.push((self.selection.active.row, self.selection.active.row));
        }
        spans.sort_unstable();
        if let Some(loaded) = self.loaded_rows(&spans) {
            return loaded;
        }
        for (top, bottom) in spans {
            let end = bottom.min(result.rows.len().saturating_sub(1));
            for row in result.rows.get(top..=end).into_iter().flatten() {
                if let ViewRow::Data { id, .. } = row
                    && seen.insert(*id)
                {
                    rows.push(*id);
                }
            }
        }
        rows
    }

    /// The row after one in the table's own order.
    fn next_in_table(&self, id: RowId) -> Option<RowId> {
        let at = self.table().row_of(id)?;
        self.table().row_id(at + 1)
    }

    /// Adds an empty row above or below the active row, in the table's
    /// order, and makes it active. A sorted view shows it where the
    /// sort puts it. In an empty view the row goes at the end.
    ///
    /// A paged source is sent the new row and shows it once it has
    /// confirmed it, so its ID is not known here and `None` comes
    /// back. The row it goes before must be loaded: when the active row
    /// or, adding below, the row after it is still a placeholder, the
    /// insert is refused ([`GridEvent::Refused`]) rather than sent
    /// without a place, which would put the row at the end. On a
    /// read-only table ([`GridState::is_read_only`]) it is refused too.
    pub fn insert_row(&mut self, below: bool, cx: &mut Context<Self>) -> Option<RowId> {
        if self.refuse_read_only(cx) {
            return None;
        }
        let active = self.selection.active;
        if self.is_paged() && !self.paged_neighbour_loaded(active.row, below) {
            let why = "the row to add next to is not loaded yet";
            cx.emit(GridEvent::Refused(why.to_owned()));
            return None;
        }
        let before = match self.row_id(active.row) {
            Some(_) if below && self.is_paged() => self.row_id(active.row + 1),
            Some(id) if below => self.next_in_table(id),
            Some(id) => Some(id),
            None => None,
        };
        let edit = Edit::InsertRow { values: Vec::new(), before };
        if self.is_paged() {
            if let Err(reason) = self.apply(&[edit], cx) {
                cx.emit(GridEvent::Refused(reason));
            }
            return None;
        }
        let version = self.table().version();
        let id = match self.log.apply(&mut self.source, &[edit]) {
            Ok(changes) => changes.iter().find_map(|change| match change {
                grid_core::Change::Inserted { row } => Some(*row),
                _ => None,
            }),
            Err(error) => {
                self.after_refused(version, cx);
                cx.emit(GridEvent::Refused(error.to_string()));
                return None;
            }
        };
        self.changed(cx);
        if let Some(id) = id {
            self.go_to_row(id, cx);
        }
        id
    }

    /// Whether the rows a paged insert at `row` is placed by are
    /// loaded: the row itself, and adding below, the one after it.
    /// Past the last row there is nothing to wait for.
    fn paged_neighbour_loaded(&mut self, row: usize, below: bool) -> bool {
        let rows = self.row_count();
        let loaded = |state: &mut Self, at: usize| at >= rows || state.row_id(at).is_some();
        loaded(self, row) && (!below || loaded(self, row + 1))
    }

    /// Makes a row's cell in the active column active, if the row is
    /// shown. A big table's rows are worked out at once for it.
    fn go_to_row(&mut self, id: RowId, cx: &mut Context<Self>) {
        self.rows_now(cx);
        let result = self.result();
        let found = result
            .rows
            .iter()
            .position(|row| matches!(row, ViewRow::Data { id: shown, .. } if *shown == id));
        if let Some(row) = found {
            let column = self.selection.active.column;
            self.click(Cell { row, column }, false, false, cx);
        }
    }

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

    /// Whether rows can be moved: only in the table's own order, so
    /// not while the view is sorted or grouped.
    pub fn can_move_rows(&self) -> bool {
        self.query.sort.is_empty() && self.query.group_by.is_empty() && self.query.tree.is_none()
    }

    /// Why moving rows waits: a big table's rows are being worked out,
    /// and the rows shown, which a move is placed among, may be in
    /// another order than the query's.
    const MOVE_WAITS: &'static str = "rows cannot be moved while they are being worked out";

    /// Whether the table takes no edits at all: its source takes none,
    /// or every one of its columns is read-only.
    pub fn is_read_only(&self) -> bool {
        let edits = match &self.paged {
            Some(paged) => paged.rows.capabilities().edit,
            None => grid_core::DataSource::capabilities(&self.source).edit,
        };
        !edits || self.table().specs().iter().all(|spec| !spec.editable)
    }

    /// Refuses ([`GridEvent::Refused`]) an action that adds, deletes
    /// or fills rows when the table is read-only. Says whether it did.
    pub(crate) fn refuse_read_only(&mut self, cx: &mut Context<Self>) -> bool {
        let read_only = self.is_read_only();
        if read_only {
            cx.emit(GridEvent::Refused(READ_ONLY.to_owned()));
        }
        read_only
    }

    /// Why the rows cannot be moved now, if they cannot: the table is
    /// read-only, the view is sorted, grouped or a tree, or its rows are
    /// being worked out. The lasting reasons come first, so a reason that
    /// passes is given only when nothing else stands in the way.
    pub fn row_move_refusal(&self) -> Option<&'static str> {
        if self.is_read_only() {
            return Some(READ_ONLY);
        }
        if !self.can_move_rows() {
            return Some("rows can be moved only while the view is not sorted, grouped or a tree");
        }
        self.waiting_result().is_some().then_some(Self::MOVE_WAITS)
    }

    /// Whether moving the selected rows to just above the view row
    /// `to` would leave them where they are: they are one run of rows
    /// and `to` is inside it or just after it.
    pub fn moves_nothing(&self, to: usize) -> bool {
        let mut spans: Vec<(usize, usize)> =
            self.selection.ranges.iter().map(CellRange::rows).collect();
        if spans.is_empty() {
            spans.push((self.selection.active.row, self.selection.active.row));
        }
        spans.sort_unstable();
        let (top, mut bottom) = spans[0];
        for (start, end) in spans.iter().skip(1) {
            if *start > bottom.saturating_add(1) {
                return false;
            }
            bottom = bottom.max(*end);
        }
        (top..=bottom.saturating_add(1)).contains(&to)
    }

    /// Moves the selected rows, in their order, to just above the view
    /// row `to`, or to the end when `to` is past the last row. The
    /// selection moves with them. A move that leaves the rows where
    /// they are is not made and is not a step of undo.
    ///
    /// Refused ([`GridEvent::Refused`]) while the view is sorted or
    /// grouped, when the table is read-only, and over a paged source
    /// when the row the moved rows would go above is not loaded yet,
    /// rather than sent without a place.
    pub fn move_rows(&mut self, to: usize, cx: &mut Context<Self>) {
        if let Some(why) = self.row_move_refusal() {
            return cx.emit(GridEvent::Refused(why.to_owned()));
        }
        if self.moves_nothing(to) {
            return;
        }
        let rows = self.selected_rows();
        if rows.len() > MOST_ROWS {
            let count = rows.len();
            return cx.emit(GridEvent::Refused(format!("{count} rows is too many to move")));
        }
        let moving: HashSet<RowId> = rows.iter().copied().collect();
        // The first row from `to` on that is not itself moving; past
        // the last row shown is the end of the table.
        let before = if self.is_paged() {
            match self.paged_row_after(to, &moving) {
                Ok(before) => before,
                Err(why) => return cx.emit(GridEvent::Refused(why.to_owned())),
            }
        } else {
            let result = self.result();
            result.rows.iter().skip(to).find_map(|row| match row {
                ViewRow::Data { id, .. } if !moving.contains(id) => Some(*id),
                _ => None,
            })
        };
        let edits: Vec<Edit> = rows.iter().map(|row| Edit::MoveRow { row: *row, before }).collect();
        if let Err(reason) = self.apply(&edits, cx) {
            cx.emit(GridEvent::Refused(reason));
        }
    }

    /// The first loaded row from `to` on that is not moving, in a
    /// paged grid; `None` past the last row. A placeholder met first is
    /// refused, since the move's place is not known, and so is the end
    /// while the row count is not exact.
    fn paged_row_after(
        &mut self,
        to: usize,
        moving: &HashSet<RowId>,
    ) -> Result<Option<RowId>, &'static str> {
        let rows = self.row_count();
        // At most every moving row is stepped over before another.
        let last = rows.min(to.saturating_add(moving.len()).saturating_add(1));
        for at in to..last {
            match self.row_id(at) {
                Some(id) if moving.contains(&id) => {}
                Some(id) => return Ok(Some(id)),
                None => return Err("the row to move next to is not loaded yet"),
            }
        }
        // The end of the source is past rows not seen until the count
        // is exact.
        if !matches!(self.row_total(), grid_core::Count::Exact(_)) {
            return Err("the end of the rows is not known yet");
        }
        Ok(None)
    }

    /// Fills from the last selected range to a cell outside it, as
    /// dragging the fill handle does: down or up when the cell is above
    /// or below the range, else left or right. Each column, or each
    /// row, continues its own series (see [`continue_series`]). The
    /// selection grows to cover the cells filled. Says whether it
    /// filled. Refused on a read-only table.
    pub fn fill_to(&mut self, to: Cell, cx: &mut Context<Self>) -> bool {
        if self.refuse_read_only(cx) {
            return false;
        }
        let Some(range) = self.selection.ranges.last().copied() else { return false };
        let ((top, bottom), (left, right)) = (range.rows(), range.columns());
        let last_row = self.row_count().saturating_sub(1);
        let last_column = self.column_count().saturating_sub(1);
        let to = Cell { row: to.row.min(last_row), column: to.column.min(last_column) };
        let down = to.row > bottom;
        let vertical = down || to.row < top;
        let (rows, columns) = if vertical {
            ((top.min(to.row), bottom.max(to.row)), (left, right))
        } else if to.column > right || to.column < left {
            ((top, bottom), (left.min(to.column), right.max(to.column)))
        } else {
            return false;
        };
        let cells = (rows.1 - rows.0 + 1).saturating_mul(columns.1 - columns.0 + 1);
        if cells > MOST_CELLS {
            cx.emit(GridEvent::Refused(format!("{cells} cells is too many to fill")));
            return false;
        }
        if self.unless_loaded(
            &[rows],
            "fill",
            move |state, cx| {
                state.fill_to(to, cx);
            },
            cx,
        ) {
            return false;
        }
        // Lines of cells along the fill, each from its seed outward.
        let mut lines: Vec<Vec<Cell>> = Vec::new();
        if vertical {
            for column in columns.0..=columns.1 {
                let mut line: Vec<Cell> =
                    (rows.0..=rows.1).map(|row| Cell { row, column }).collect();
                if !down {
                    line.reverse();
                }
                lines.push(line);
            }
        } else {
            let right_ward = to.column > right;
            for row in rows.0..=rows.1 {
                let mut line: Vec<Cell> =
                    (columns.0..=columns.1).map(|column| Cell { row, column }).collect();
                if !right_ward {
                    line.reverse();
                }
                lines.push(line);
            }
        }
        let seed_len = if vertical { bottom - top + 1 } else { right - left + 1 };
        let mut edits = Vec::new();
        for line in lines {
            let (seed, rest) = line.split_at(seed_len.min(line.len()));
            // Group rows are stepped over, in the seed and in the fill.
            let seed: Vec<Value> =
                seed.iter().filter_map(|cell| self.cell_value(cell.row, cell.column)).collect();
            let targets: Vec<Cell> =
                rest.iter().copied().filter(|cell| self.row_id(cell.row).is_some()).collect();
            let values = continue_series(&seed, targets.len());
            for (cell, value) in targets.iter().zip(values) {
                let (Some(id), Some(spec)) = (self.row_id(cell.row), self.spec(cell.column)) else {
                    continue;
                };
                let locked = self.locked.contains(&(id, spec.id.clone()));
                if crate::editors::takes_edits(spec) && !locked && spec.ty.accepts(&value) {
                    edits.push(Edit::SetCell { row: id, column: spec.id.clone(), value });
                }
            }
        }
        match self.apply(&edits, cx) {
            Ok(()) => {
                let anchor = Cell { row: rows.0, column: columns.0 };
                let head = Cell { row: rows.1, column: columns.1 };
                self.selection.click(anchor, false, false);
                self.selection.click(head, true, false);
                self.hold_selection();
                cx.emit(GridEvent::SelectionChanged);
                cx.notify();
                true
            }
            Err(reason) => {
                cx.emit(GridEvent::Refused(reason));
                false
            }
        }
    }

    /// Fills the selection from its top row, or, when one row is
    /// selected, from the row above it. The seed is copied. Refused on
    /// a read-only table, as every fill is.
    pub fn fill_down(&mut self, cx: &mut Context<Self>) {
        self.fill_along(true, cx);
    }

    /// Fills the selection from its first column, or, when one column
    /// is selected, from the column before it.
    pub fn fill_right(&mut self, cx: &mut Context<Self>) {
        self.fill_along(false, cx);
    }

    fn fill_along(&mut self, down: bool, cx: &mut Context<Self>) {
        if self.refuse_read_only(cx) {
            return;
        }
        let Some(range) = self.selection.ranges.last().copied() else { return };
        let ((top, bottom), (left, right)) = (range.rows(), range.columns());
        let (anchor, head, to) = if down {
            let from = if top == bottom { top.checked_sub(1) } else { Some(top) };
            let Some(from) = from else { return };
            (
                Cell { row: from, column: left },
                Cell { row: from, column: right },
                Cell { row: bottom, column: left },
            )
        } else {
            let from = if left == right { left.checked_sub(1) } else { Some(left) };
            let Some(from) = from else { return };
            (
                Cell { row: top, column: from },
                Cell { row: bottom, column: from },
                Cell { row: top, column: right },
            )
        };
        let selection = self.selection.clone();
        self.selection.click(anchor, false, false);
        self.selection.click(head, true, false);
        if !self.fill_to(to, cx) {
            self.selection = selection;
            self.hold_selection();
        }
    }

    /// Moves the selected rows up or down past one row, with the
    /// keyboard.
    pub fn move_rows_by(&mut self, down: bool, cx: &mut Context<Self>) {
        let spans: Vec<(usize, usize)> =
            self.selection.ranges.iter().map(CellRange::rows).collect();
        let top = spans.iter().map(|span| span.0).min().unwrap_or(self.selection.active.row);
        let bottom = spans.iter().map(|span| span.1).max().unwrap_or(self.selection.active.row);
        let to = if down {
            bottom.saturating_add(2)
        } else if let Some(above) = top.checked_sub(1) {
            above
        } else {
            return;
        };
        if down && bottom + 1 >= self.row_count() {
            return;
        }
        self.move_rows(to, cx);
    }
}
