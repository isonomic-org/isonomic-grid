// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Merged cells: areas declared by row and column ID that lay out,
//! paint, hit test and take the keyboard as their top-left cell. An
//! area is found in the view each time the rows or columns change;
//! one a sort, a filter or a moved column breaks apart, or one that
//! crosses into pinned rows or columns, is left out of that view.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use grid_core::{ColumnId, RowId};
use grid_interact::{Cell, Move};
use grid_layout::{GridLayout, Merge, MergeRefusal, Merges, Viewport};
use grid_query::{ViewResult, ViewRow};
use ui::{Bounds, Context, Pixels};

use crate::a11y::{AccessibleNode, AccessibleRole};
use crate::state::GridState;

/// An area of cells merged into its top-left one: the row and column
/// it starts at, by ID, and how many rows of the table and columns
/// after it it covers.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CellSpan {
    /// The top row.
    pub row: RowId,
    /// The left column.
    pub column: ColumnId,
    /// How many rows it covers, in the table's order.
    pub rows: usize,
    /// How many columns it covers, in the table's order.
    pub columns: usize,
}

impl CellSpan {
    /// An area `rows` tall and `columns` wide from a cell.
    pub fn new(row: RowId, column: ColumnId, rows: usize, columns: usize) -> Self {
        Self { row, column, rows, columns }
    }
}

/// What the view was laid out from when the areas were last found.
type Stamp = (u64, Vec<usize>, (usize, usize), (usize, usize));

/// What the grid holds of its merged areas.
#[derive(Default)]
pub(crate) struct Merging {
    spans: Vec<CellSpan>,
    version: u64,
    found: Option<(Rc<ViewResult>, Stamp, Rc<Merges>)>,
}

impl GridState {
    /// Merges areas of cells, each into its top-left cell, in place of
    /// those set before; says which were refused, by place, and why:
    /// an area of one cell, of more than `grid_layout::MOST_MERGED`
    /// rows or columns, past the table's rows or columns, or
    /// overlapping one before it. Over a paged source no area shows.
    pub fn set_cell_spans(
        &mut self,
        spans: Vec<CellSpan>,
        cx: &mut Context<Self>,
    ) -> Vec<(usize, MergeRefusal)> {
        let table = self.table();
        let mut taken = Merges::default();
        let mut kept = Vec::new();
        let mut refused = Vec::new();
        for (at, span) in spans.into_iter().enumerate() {
            let place = table.row_of(span.row).zip(table.column_index(&span.column));
            let fits = place.is_some_and(|(row, column)| {
                row.saturating_add(span.rows) <= table.len()
                    && column.saturating_add(span.columns) <= table.specs().len()
            });
            let (row, column) = place.unwrap_or_default();
            match taken.add(Merge::new(row, column, span.rows, span.columns)) {
                Err(MergeRefusal::TooSmall) => refused.push((at, MergeRefusal::TooSmall)),
                Err(MergeRefusal::TooLarge) => refused.push((at, MergeRefusal::TooLarge)),
                _ if !fits => refused.push((at, MergeRefusal::Outside)),
                Err(why) => refused.push((at, why)),
                Ok(()) => kept.push(span),
            }
        }
        self.merging.spans = kept;
        self.merging.version += 1;
        self.merging.found = None;
        cx.notify();
        refused
    }

    /// The merged areas set, refused ones left out.
    pub fn cell_spans(&self) -> &[CellSpan] {
        &self.merging.spans
    }

    /// The areas as the view is now, by view row and shown column.
    pub(crate) fn merges(&mut self) -> Rc<Merges> {
        if self.merging.spans.is_empty() || self.is_paged() {
            return Rc::default();
        }
        let result = self.result();
        let stamp: Stamp = (
            self.data_version() ^ self.merging.version.rotate_left(32),
            self.columns.clone(),
            (self.row_pins.leading, self.row_pins.trailing),
            (self.column_pins.leading, self.column_pins.trailing),
        );
        if let Some((rows, at, found)) = &self.merging.found
            && Rc::ptr_eq(rows, &result)
            && *at == stamp
        {
            return found.clone();
        }
        let found = Rc::new(self.find_merges(&result));
        self.merging.found = Some((result, stamp, found.clone()));
        found
    }

    /// Finds each area in the view: its rows next to each other in the
    /// table's order, its columns shown next to each other in the
    /// table's order, and inside one band of pins each way.
    fn find_merges(&self, result: &ViewResult) -> Merges {
        let table = self.table();
        let tops: HashSet<RowId> = self.merging.spans.iter().map(|span| span.row).collect();
        let mut places = HashMap::new();
        for (at, row) in result.rows.iter().enumerate() {
            if let ViewRow::Data { id, .. } = row
                && tops.contains(id)
            {
                places.insert(*id, at);
            }
        }
        let band = |pins: grid_layout::Pins, count: usize, at: usize| {
            let lead = pins.leading.min(count);
            let tail = count - pins.trailing.min(count - lead);
            u8::from(at >= lead) + u8::from(at >= tail)
        };
        let (rows, columns) = (result.rows.len(), self.columns.len());
        let mut merges = Merges::default();
        for span in &self.merging.spans {
            let Some(&top) = places.get(&span.row) else { continue };
            let Some(first) = table.row_of(span.row) else { continue };
            let Some(index) = table.column_index(&span.column) else { continue };
            let Some(left) = self.columns.iter().position(|at| *at == index) else { continue };
            let (bottom, right) = (top + span.rows - 1, left + span.columns - 1);
            if bottom >= rows || right >= columns {
                continue;
            }
            let rows_kept = (1..span.rows).all(|k| match &result.rows[top + k] {
                ViewRow::Data { id, .. } => table.row_of(*id) == Some(first + k),
                _ => false,
            });
            let columns_kept = (1..span.columns).all(|k| self.columns[left + k] == index + k);
            let one_band = band(self.row_pins, rows, top) == band(self.row_pins, rows, bottom)
                && band(self.column_pins, columns, left) == band(self.column_pins, columns, right);
            if rows_kept && columns_kept && one_band {
                let _ = merges.add(Merge::new(top, left, span.rows, span.columns));
            }
        }
        merges
    }

    /// Steps the keyboard over merged areas: a step right or down from
    /// inside one leaves it past its far edge, and a step that lands
    /// inside one lands on its top-left cell. A range the keys extend
    /// goes cell by cell.
    pub(crate) fn step_over_merges(&mut self, step: Move, from: Cell, extend: bool) {
        let merges = self.merges();
        if merges.is_empty() || extend {
            return;
        }
        let mut to = self.selection.active;
        if let Some(area) = merges.at(from.row, from.column)
            && area.covers(to.row, to.column)
        {
            let (rows, columns) = (self.row_count(), self.column_count());
            match step {
                Move::Right => to.column = (area.column + area.columns).min(columns - 1),
                Move::Down => to.row = (area.row + area.rows).min(rows - 1),
                _ => {}
            }
        }
        let (row, column) = merges.anchor(to.row, to.column);
        let to = Cell { row, column };
        if to != self.selection.active {
            self.selection = grid_interact::Selection::at(to);
            self.hold_selection();
        }
    }
}

/// A place in view coordinates: left, top, width and height.
type Place = (f32, f32, f32, f32);

/// The merged areas as one frame draws them.
pub(crate) struct Merged {
    merges: Rc<Merges>,
    /// Each area drawn, by the cell it is drawn from: the cell it
    /// stands for and where.
    drawn: HashMap<(usize, usize), (Cell, Place)>,
}

impl Merged {
    /// The areas of a frame: each drawn once, from its top-left cell,
    /// or from the first cell of it in view when that one is not.
    pub(crate) fn new(
        state: &mut GridState,
        (layout, viewport): (&GridLayout, &Viewport),
        rows: &[(usize, f32, f32, bool)],
        columns: &[(usize, f32, f32, bool)],
    ) -> Self {
        let merges = state.merges();
        let mut drawn = HashMap::new();
        let mut seen = HashSet::new();
        if !merges.is_empty() {
            for (row, ..) in rows {
                for (column, ..) in columns {
                    let Some(area) = merges.at(*row, *column) else { continue };
                    if !seen.insert((area.row, area.column)) {
                        continue;
                    }
                    let Some(rect) = layout.merged_rect(viewport, &area) else { continue };
                    let anchor = Cell { row: area.row, column: area.column };
                    drawn.insert(
                        (*row, *column),
                        (anchor, (rect.x, rect.y, rect.width, rect.height)),
                    );
                }
            }
        }
        Self { merges, drawn }
    }

    /// Where a cell is drawn: its own place, the whole area for the
    /// cell an area is drawn from, or `None` for a cell an area covers.
    pub(crate) fn place(&self, cell: Cell, own: Place) -> Option<Place> {
        if let Some((_, place)) = self.drawn.get(&(cell.row, cell.column)) {
            return Some(*place);
        }
        self.merges.at(cell.row, cell.column).is_none().then_some(own)
    }

    /// The cell a drawn cell stands for: the top-left of its area.
    pub(crate) fn stand(&self, cell: Cell) -> Cell {
        self.drawn.get(&(cell.row, cell.column)).map_or(cell, |(anchor, _)| *anchor)
    }

    /// Rules cut where they would cross an area drawn: a line under a
    /// row or beside a column stops at its edges. `at` places view
    /// coordinates in the window.
    pub(crate) fn cut(
        &self,
        rules: Vec<Bounds<Pixels>>,
        at: &dyn Fn(f32, f32, f32, f32) -> Bounds<Pixels>,
    ) -> Vec<Bounds<Pixels>> {
        if self.drawn.is_empty() {
            return rules;
        }
        let areas: Vec<Bounds<Pixels>> =
            self.drawn.values().map(|(_, (x, y, w, h))| at(*x, *y, *w, *h)).collect();
        let mut out = Vec::with_capacity(rules.len());
        for rule in rules {
            let mut pieces = vec![rule];
            for area in &areas {
                pieces = pieces.into_iter().flat_map(|piece| split(piece, area)).collect();
            }
            out.extend(pieces);
        }
        out
    }

    /// The areas, for the frame to keep.
    pub(crate) fn merges(&self) -> Rc<Merges> {
        self.merges.clone()
    }
}

/// A rule with what lies inside an area taken out: a line across it
/// that does not run along its edge.
fn split(rule: Bounds<Pixels>, area: &Bounds<Pixels>) -> Vec<Bounds<Pixels>> {
    let across = rule.size.width >= rule.size.height;
    let (start, end, at, thick) = match across {
        true => (rule.origin.x, rule.right(), rule.origin.y, rule.size.height),
        false => (rule.origin.y, rule.bottom(), rule.origin.x, rule.size.width),
    };
    let (from, to, low, high) = match across {
        true => (area.origin.x, area.right(), area.origin.y, area.bottom()),
        false => (area.origin.y, area.bottom(), area.origin.x, area.right()),
    };
    // Lines along the area's edges stay; so do those clear of it.
    if at + thick <= low + thick || at >= high - thick || to <= start || from >= end {
        return vec![rule];
    }
    let piece = |a: Pixels, b: Pixels| match across {
        true => Bounds::new(ui::point(a, rule.origin.y), ui::size(b - a, rule.size.height)),
        false => Bounds::new(ui::point(rule.origin.x, a), ui::size(rule.size.width, b - a)),
    };
    let mut out = Vec::new();
    if from > start {
        out.push(piece(start, from));
    }
    if to < end {
        out.push(piece(to, end));
    }
    out
}

/// Leaves cells an area covers out of what assistive technology is
/// given, and says each top-left cell's spans.
pub(crate) fn describe(nodes: &mut Vec<AccessibleNode>, merges: &Merges) {
    if merges.is_empty() {
        return;
    }
    nodes.retain_mut(|node| {
        let cell = matches!(node.role, AccessibleRole::Cell | AccessibleRole::Link);
        let Some(row) = node.row.filter(|_| cell) else { return true };
        let Some(area) = merges.at(row, node.column) else { return true };
        if (area.row, area.column) != (row, node.column) {
            return false;
        }
        node.span = Some((area.rows, area.columns));
        true
    });
}
