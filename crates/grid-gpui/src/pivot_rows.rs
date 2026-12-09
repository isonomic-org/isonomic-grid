// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A pivot shown in a grid: its row groups as a tree under the row of
//! the next field out, each opened and closed in the grid, with the
//! arrow in the column of the row's own key.

use grid_core::{
    ColumnId, Expansion, OpenGroups, PivotColumn, SortKey, TreeSpec, Value, ViewQuery,
};
use grid_interact::Cell;
use grid_query::ViewRow;
use ui::Context;

use crate::pivot_table::{PIVOT_PARENT, PIVOT_TOTALS, PivotTable};
use crate::state::GridState;

/// What a grid on a pivot keeps of it: each table row's path of keys
/// (`None` for the row of totals) and how many fields go down the side.
pub(crate) struct PivotRows {
    paths: Vec<Option<Vec<Value>>>,
    /// Whether each table row has rows under it.
    has_rows: Vec<bool>,
    pub(crate) fields: usize,
    /// The pivot's query, which drill-through narrows.
    query: ViewQuery,
    /// The columns of the table the pivot reads.
    schema: Vec<grid_core::ColumnSpec>,
    /// Each column of figures by ID, with what it is.
    figures: Vec<(ColumnId, PivotColumn)>,
}

/// What a pivot's figure is made of: where it is, and the flat query
/// whose rows make it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct DrillThrough {
    /// The keys of its row group, outermost first; empty on the row of
    /// totals.
    pub rows: Vec<Value>,
    /// Its column: the keys across the top and which figure.
    pub column: PivotColumn,
    /// The pivot's filter and search with a test per key, the pivot
    /// dropped: run against the source, it gives the rows behind the
    /// figure.
    pub query: ViewQuery,
}

impl GridState {
    /// A grid on a pivot: its table titled by the innermost keys, with
    /// the outer keys in levels of column groups above them, and its
    /// row groups as a tree, each open or closed as the pivot's query
    /// says (and sorted by the figure the pivot's rows are ordered by,
    /// if any), opened and closed as a tree's rows are
    /// ([`toggle_group`](Self::toggle_group), the arrow, Left and
    /// Right). The column of parents is not shown.
    pub fn from_pivot(pivot: &PivotTable, cx: &mut Context<Self>) -> Self {
        let (table, groups) = pivot.grouped();
        let parent = ColumnId::new(PIVOT_PARENT);
        let parent_at = table.column_index(&parent);
        let ids = table.row_ids().to_vec();
        let mut state = Self::new(table, cx);
        state.column_groups = groups;
        let Some(parent_at) = parent_at else { return state };
        let totals_at = state.table().column_index(&ColumnId::new(PIVOT_TOTALS));
        for hidden in [Some(parent_at), totals_at].into_iter().flatten() {
            if let Some(at) = state.columns.iter().position(|column| *column == hidden) {
                state.columns.remove(at);
                state.widths.remove(at);
            }
        }
        let fields = pivot.spec().map_or(0, |spec| spec.rows.len());
        let paths: Vec<Option<Vec<Value>>> =
            (0..ids.len()).map(|row| pivot.path(row).map(<[_]>::to_vec)).collect();
        let mut has_rows = vec![false; ids.len()];
        for parent in pivot.parents().into_iter().flatten() {
            if let Some(has) = has_rows.get_mut(parent) {
                *has = true;
            }
        }
        state.query.tree = Some(TreeSpec { parent });
        let figures = pivot.result.columns.iter().map(|column| (column.id(), column.clone()));
        state.pivot = Some(Box::new(PivotRows {
            paths,
            has_rows,
            fields,
            query: pivot.query().clone(),
            schema: pivot.source_specs().to_vec(),
            figures: figures.collect(),
        }));
        state.query.expanded =
            state.pivot_expansion_by_ids(&pivot.query().expanded).unwrap_or_default();
        // A pivot ordered by a figure shows as sorted by that column.
        let order = pivot.spec().and_then(|spec| spec.row_order.as_ref());
        if let Some(order) =
            order.filter(|order| state.table().column_index(&order.column.id()).is_some())
        {
            let key = SortKey { column: order.column.id(), direction: order.direction };
            state.query.sort = state.totals_last(vec![key]);
        }
        state
    }

    /// A view row's path of keys in the pivot the grid shows: `None`
    /// for the row of totals, past the end, or a grid not on a pivot.
    pub fn pivot_path(&mut self, row: usize) -> Option<Vec<Value>> {
        let id = self.row_id(row)?;
        let at = self.table().row_of(id)?;
        self.pivot.as_ref()?.paths.get(at)?.clone()
    }

    /// Which row groups of the pivot the grid shows open, by path of
    /// keys, to lay the pivot out again with: `None` for a grid not on
    /// a pivot or one no longer shown as its tree. When the grid was
    /// given every row group, the closed ones are named; otherwise the
    /// open ones, so a group the grid was not given counts as closed.
    pub fn pivot_expanded(&mut self) -> Option<Expansion> {
        self.query.tree.as_ref().filter(|tree| tree.parent.as_str() == PIVOT_PARENT)?;
        let pivot = self.pivot.as_ref()?;
        let ids = self.table().row_ids();
        let shown = OpenGroups::new(&self.query.expanded);
        let (mut open, mut closed, mut whole) = (Vec::new(), Vec::new(), true);
        for (at, path) in pivot.paths.iter().enumerate() {
            let Some(path) = path.as_ref().filter(|path| path.len() < pivot.fields) else {
                continue;
            };
            whole &= pivot.has_rows[at];
            let is_open = pivot.has_rows[at]
                && ids.get(at).is_some_and(|id| shown.is_open(&[Value::Ref(id.0)]));
            if is_open { &mut open } else { &mut closed }.push(path.clone());
        }
        Some(match (whole, closed.is_empty()) {
            (true, true) => Expansion::All,
            (true, false) => Expansion::AllExcept(closed),
            (false, _) => Expansion::Only(open),
        })
    }

    /// What the figure at a view row and shown column is made of:
    /// `None` on a column of keys, a group row, past the end, or a grid
    /// not on a pivot.
    pub fn drill_through(&mut self, row: usize, column: usize) -> Option<DrillThrough> {
        let id = self.spec(column)?.id.clone();
        let rows = match self.row_id(row) {
            Some(_) => self.pivot_path(row).unwrap_or_default(),
            None => return None,
        };
        let pivot = self.pivot.as_ref()?;
        let made = pivot.figures.iter().find(|(at, _)| *at == id)?.1.clone();
        let query = pivot.query.drill_through(&rows, &made.path)?;
        Some(DrillThrough { rows, column: made, query })
    }

    /// A view row of the pivot by its keys: `None` past the end or on a
    /// grid not on a pivot.
    pub(crate) fn pivot_row_ref(&mut self, row: usize) -> Option<grid_core::PivotRowRef> {
        self.pivot.as_ref()?;
        let id = self.row_id(row)?;
        let at = self.table().row_of(id)?;
        match self.pivot.as_ref()?.paths.get(at)? {
            Some(path) => Some(grid_core::PivotRowRef::Group(path.clone())),
            None => Some(grid_core::PivotRowRef::Totals),
        }
    }

    /// Where a cell of a pivot's row, held by its keys, is shown now.
    pub(crate) fn find_pivot_cell(
        &mut self,
        row: &grid_core::PivotRowRef,
        column: &ColumnId,
    ) -> Option<Cell> {
        let pivot = self.pivot.as_ref()?;
        let at = pivot.paths.iter().position(|path| match (row, path) {
            (grid_core::PivotRowRef::Group(keys), Some(path)) => Value::same_path(keys, path),
            (grid_core::PivotRowRef::Totals, None) => true,
            _ => false,
        })?;
        let id = self.table().row_id(at)?;
        let shown = self.columns.iter().position(|index| {
            self.table().specs().get(*index).is_some_and(|spec| spec.id == *column)
        })?;
        let rows = self.result();
        let view_row = rows
            .rows
            .iter()
            .position(|row| matches!(row, ViewRow::Data { id: at, .. } if *at == id))?;
        Some(Cell { row: view_row, column: shown })
    }

    /// The pivot's query, with the grid's expansion by keys and its
    /// order by a figure (`row_order`), to lay the pivot out again as it
    /// is shown: `None` for a grid not on a pivot.
    /// With [`view_state`](Self::view_state), what a host saves.
    pub fn pivot_query(&mut self) -> Option<ViewQuery> {
        let mut query = self.pivot.as_ref()?.query.clone();
        let expanded = self.pivot_expanded().unwrap_or_else(|| query.expanded.clone());
        // The grid's order by a figure; by keys when it sorts by
        // nothing, first by a key, or by a figure the pivot cannot
        // order by (the smallest or largest text).
        let order = self.pivot_order();
        let schema = &self.pivot.as_ref()?.schema;
        if let Some(spec) = query.pivot.as_mut() {
            let order = order.filter(|(column, _)| spec.can_order_by(column, schema));
            spec.row_order =
                order.map(|(column, direction)| grid_core::PivotOrder::new(column, direction));
        }
        Some(ViewQuery { expanded, ..query })
    }

    /// An expansion by keys, as saved, as the grid's tree holds it:
    /// by the IDs of its rows. `None` for a grid not on a pivot.
    pub(crate) fn pivot_expansion_by_ids(&self, by_keys: &Expansion) -> Option<Expansion> {
        let pivot = self.pivot.as_ref()?;
        let open = OpenGroups::new(by_keys);
        let ids = self.table().row_ids();
        let closed: Vec<Vec<Value>> = (0..pivot.paths.len())
            .filter(|at| pivot.has_rows[*at])
            .filter(|at| pivot.paths[*at].as_ref().is_some_and(|path| !open.is_open(path)))
            .filter_map(|at| ids.get(at).map(|id| vec![Value::Ref(id.0)]))
            .collect();
        Some(if closed.is_empty() { Expansion::All } else { Expansion::AllExcept(closed) })
    }

    /// A sort as a grid on a pivot keeps it: first by the row of
    /// totals, so it stays last, then as asked. No sort stays none, and
    /// a grid not on a pivot keeps the sort as given.
    pub(crate) fn totals_last(&self, sort: Vec<SortKey>) -> Vec<SortKey> {
        let totals = ColumnId::new(PIVOT_TOTALS);
        if self.pivot.is_none() || self.table().column_index(&totals).is_none() {
            return sort;
        }
        let rest: Vec<SortKey> = sort.into_iter().filter(|key| key.column != totals).collect();
        if rest.is_empty() {
            return rest;
        }
        let first = SortKey { column: totals, direction: grid_core::Direction::Ascending };
        std::iter::once(first).chain(rest).collect()
    }

    /// The figure the pivot's rows are ordered by, and which way: the
    /// figure the grid sorts by first; `None` when it sorts by nothing,
    /// or first by a column of keys.
    pub fn pivot_order(&self) -> Option<(PivotColumn, grid_core::Direction)> {
        let pivot = self.pivot.as_ref()?;
        let first = self.query.sort.iter().find(|key| key.column.as_str() != PIVOT_TOTALS)?;
        let (_, column) = pivot.figures.iter().find(|(id, _)| *id == first.column)?;
        Some((column.clone(), first.direction))
    }

    /// Tells the host what the figure at a cell is made of, when it is
    /// one; whether it was.
    pub(crate) fn drill(&mut self, cell: Cell, cx: &mut Context<Self>) -> bool {
        if self.pivot.is_none() {
            return false;
        }
        let Some(drill) = self.drill_through(cell.row, cell.column) else { return false };
        cx.emit(crate::GridEvent::DrillThrough(Box::new(drill)));
        true
    }

    /// Whether a shown column is the one a tree row's arrow is in: the
    /// first, or on a pivot the column of the row's own key.
    pub(crate) fn is_tree_column(&mut self, row: usize, column: usize) -> bool {
        if self.pivot.is_none() {
            return column == 0;
        }
        let Some(level) = self.spec(column).and_then(|spec| key_level(spec.id.as_str())) else {
            return false;
        };
        matches!(self.result().rows.get(row), Some(ViewRow::Data { depth, .. }) if *depth == level)
    }
}

/// The level of a pivot's column of keys, by its ID.
fn key_level(id: &str) -> Option<usize> {
    id.strip_prefix("pivot-row:")?.parse().ok()
}
