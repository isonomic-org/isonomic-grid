// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The grid's view saved and restored: [`GridViewState`].

use std::collections::HashSet;

use grid_core::{
    CellRef, ColumnId, ColumnLayout, FilterTree, GridViewState, RangeRef, Skipped, ViewQuery,
};
use grid_interact::{Cell, CellRange, Selection};
use grid_layout::Pins;
use ui::Context;

use crate::state::{GridEvent, GridState};

impl GridState {
    /// The view as it is now, to save: the columns shown with their
    /// widths, the pinned columns, the query, the filters and the
    /// active cell. The query's filter is the one the column filters
    /// and the filter tree make together. On a grid on a pivot, the
    /// open row groups are saved by their keys, as
    /// [`pivot_expanded`](Self::pivot_expanded) gives them, so the view
    /// restores over the pivot laid out again, and the active cell's row
    /// by its keys too (`active_pivot_row`).
    pub fn view_state(&mut self) -> GridViewState {
        let specs = self.table().specs();
        // Columns folded on a narrow grid are saved where they were.
        let (shown, widths) = self.unfolded();
        let columns = shown
            .iter()
            .zip(&widths)
            .filter_map(|(index, width)| {
                Some(ColumnLayout { column: specs.get(*index)?.id.clone(), width: *width })
            })
            .collect();
        let active = self.cell_ref(self.selection.active);
        // A range with a corner on a row with no ID is not saved, nor
        // any on a pivot, whose rows' IDs change when it is laid out
        // again; nor where a pivot is scrolled.
        let on_pivot = self.pivot.is_some();
        let ranges = if on_pivot { Vec::new() } else { self.selection.ranges.clone() };
        let selection = (ranges.iter())
            .filter_map(|range| {
                Some(RangeRef {
                    anchor: self.cell_ref(range.anchor)?,
                    head: self.cell_ref(range.head)?,
                })
            })
            .collect();
        // On a pivot, open groups are saved by their keys, which a
        // pivot laid out again finds; its rows' IDs may differ.
        let mut query = self.query.clone();
        if let Some(expanded) = self.pivot_expanded() {
            query.expanded = expanded;
        }
        GridViewState {
            columns,
            pinned_left: self.column_pins.leading,
            pinned_right: self.column_pins.trailing,
            query,
            column_filters: self.column_filters.clone(),
            filter_tree: self.builder.clone(),
            column_any: (self.column_any.iter())
                .filter(|id| self.column_sections(id).both())
                .cloned()
                .collect(),
            active,
            active_pivot_row: self.pivot_row_ref(self.selection.active.row),
            selection,
            pinned_top: self.row_pins.leading,
            pinned_bottom: self.row_pins.trailing,
            scroll_anchor: self.scroll_anchor().filter(|_| !on_pivot),
            density: self.density,
            flex: (self.sizing.flex.iter())
                .filter(|(id, _)| self.table().column_index(id).is_some())
                .map(|(id, flex)| (id.clone(), *flex))
                .collect(),
            fit_width: self.sizing.fit_width,
            pages: self.paging.pages,
            filter_row: self.filter_row,
            row_heights: self.row_heights(),
            row_rems: self.every_row_height(),
            wrapped: {
                let mut wrapped = self.wrapped_columns();
                wrapped.retain(|id| self.table().column_index(id).is_some());
                wrapped.sort();
                wrapped
            },
            auto_row_heights: self.auto_row_heights(),
            style_rules: self.style_rules().to_vec(),
            closed_groups: self.closed_column_groups(),
            filter_row_operators: self.saved_filter_row_kinds(),
        }
    }

    /// A shown cell by its row's and column's IDs: `None` on a row with
    /// no ID, such as a group's, or past the end.
    fn cell_ref(&mut self, cell: Cell) -> Option<CellRef> {
        let column = self.spec(cell.column)?.id.clone();
        Some(CellRef { row: self.row_id(cell.row)?, column })
    }

    /// Shows a saved view over the table as it is now, and says what
    /// it left out. Columns the table no longer has are dropped from
    /// the layout, the sort, the grouping and the aggregates; a filter
    /// that no longer fits its column is dropped on its own; a query
    /// the table cannot run falls back to its filter alone, and to no
    /// filter if that does not run either. Every part dropped is in
    /// what it returns. With no
    /// known column left every column is shown, but for a pivot's
    /// column of parents, which is never shown. The open editor
    /// closes, the selection goes to the saved active cell (or the end
    /// of the last saved range found, or the first cell) and the saved
    /// ranges found, rows are pinned as saved, the view scrolls to the
    /// saved row and column in the next frame, and the undo history is
    /// kept. On a grid on a pivot,
    /// the saved expansion and active row are read by keys and a sort
    /// keeps the row of totals last. The filter row's operators are
    /// taken where their columns' controls offer them. Never refuses.
    pub fn set_view_state(
        &mut self,
        saved: &GridViewState,
        cx: &mut Context<Self>,
    ) -> Vec<Skipped> {
        let mut skipped = Vec::new();
        let specs = self.table().specs().to_vec();
        let known = |id: &ColumnId| specs.iter().any(|spec| spec.id == *id);
        let unknown = |id: &ColumnId, skipped: &mut Vec<Skipped>| {
            let gone = Skipped::Column(id.clone());
            if !skipped.contains(&gone) {
                skipped.push(gone);
            }
        };

        // Columns and widths.
        let mut columns = Vec::new();
        let mut widths = Vec::new();
        let mut seen = HashSet::new();
        for layout in &saved.columns {
            let Some(index) = specs.iter().position(|spec| spec.id == layout.column) else {
                unknown(&layout.column, &mut skipped);
                continue;
            };
            // A pivot's column of parents is never shown.
            if self.is_pivot_parent(index) {
                continue;
            }
            if seen.insert(index) {
                columns.push(index);
                let sizing = specs[index].sizing;
                widths
                    .push(sizing.clamp(layout.width).unwrap_or_else(|| specs[index].start_width()));
            }
        }
        if columns.is_empty() {
            columns = (0..specs.len()).filter(|index| !self.is_pivot_parent(*index)).collect();
            widths = columns.iter().map(|index| specs[*index].start_width()).collect();
        }
        let leading = saved.pinned_left.min(columns.len());
        let trailing = saved.pinned_right.min(columns.len() - leading);

        // The query, without what names a column the table lacks.
        let mut query = ViewQuery { filter: None, ..saved.query.clone() };
        for id in saved.query.sort.iter().map(|key| &key.column).chain(&saved.query.group_by) {
            if !known(id) {
                unknown(id, &mut skipped);
            }
        }
        for id in saved.query.aggregates.iter().map(|a| &a.column).chain(&saved.query.columns) {
            if !known(id) {
                unknown(id, &mut skipped);
            }
        }
        query.sort.retain(|key| known(&key.column));
        // A key on a column that can no longer be sorted, or names a
        // comparator the table does not know, is dropped.
        let sortable = |id: &ColumnId| self.can_sort_by_id(id);
        for key in query.sort.iter().filter(|key| !sortable(&key.column)) {
            skipped.push(Skipped::SortKey(key.column.clone()));
        }
        query.sort.retain(|key| sortable(&key.column));
        query.sort = self.compose_sort(query.sort);
        let pivot_tree =
            query.tree.as_ref().is_some_and(|tree| tree.parent.as_str() == crate::PIVOT_PARENT);
        if let Some(expanded) =
            self.pivot_expansion_by_ids(&saved.query.expanded).filter(|_| pivot_tree)
        {
            query.expanded = expanded;
        }
        query.group_by.retain(|id| known(id));
        query.aggregates.retain(|aggregate| known(&aggregate.column));
        // An aggregate naming a function the table does not know goes.
        let functions = self.table().functions();
        let unregistered = |aggregate: &grid_core::Aggregate| match aggregate.function {
            grid_core::AggregateFn::Named(name) => functions.aggregation(name.as_str()).is_none(),
            _ => false,
        };
        for aggregate in query.aggregates.iter().filter(|a| unregistered(a)) {
            if let grid_core::AggregateFn::Named(name) = aggregate.function {
                skipped.push(Skipped::Function(name.as_str().to_owned()));
            }
        }
        query.aggregates.retain(|aggregate| !unregistered(aggregate));
        query.columns.retain(|id| known(id));
        if let Some(tree) = saved.query.tree.as_ref().filter(|tree| !known(&tree.parent)) {
            unknown(&tree.parent, &mut skipped);
            query.tree = None;
        }

        // The filters, each on its own.
        let context = self.filter_context;
        let mut filters = Vec::new();
        self.column_any = saved.column_any.clone();
        let values = |condition: &grid_core::Condition| {
            matches!(condition, grid_core::Condition::InSet(_) | grid_core::Condition::NotInSet(_))
        };
        for filter in &saved.column_filters {
            if filters.iter().any(|kept: &grid_core::ColumnFilter| {
                kept.column == filter.column && values(&kept.condition) == values(&filter.condition)
            }) {
                let why = "a column has one condition and one value list; the first is kept";
                skipped.push(Skipped::ColumnFilter(filter.column.clone(), why.to_owned()));
                continue;
            }
            match self.combined(std::slice::from_ref(filter), None, context.as_ref()) {
                Ok(_) => filters.push(filter.clone()),
                Err(why) => skipped.push(Skipped::ColumnFilter(filter.column.clone(), why)),
            }
        }
        let tree = match (&saved.filter_tree, &saved.query.filter) {
            (Some(tree), _) => Some(tree.clone()),
            (None, Some(filter)) if saved.column_filters.is_empty() => {
                Some(FilterTree::Filter(filter.clone()))
            }
            _ => None,
        };
        let tree = tree.and_then(|tree| match self.combined(&[], Some(&tree), context.as_ref()) {
            Ok(_) => Some(tree),
            Err(why) => {
                skipped.push(Skipped::FilterTree(why));
                None
            }
        });
        // Each part builds alone; together they stay within the depth
        // limit or the tree goes.
        let (mut tree, filter) = match self.combined(&filters, tree.as_ref(), context.as_ref()) {
            Ok(filter) => (tree, filter),
            Err(why) => {
                if tree.is_some() {
                    skipped.push(Skipped::FilterTree(why));
                }
                match self.combined(&filters, None, context.as_ref()) {
                    Ok(filter) => (None, filter),
                    Err(why) => {
                        drop_filters(&mut filters, &why, &mut skipped);
                        (None, None)
                    }
                }
            }
        };
        query.filter = filter;
        if let Err(error) = self.try_query(&query) {
            skipped.push(Skipped::Query(error.to_string()));
            query = ViewQuery { filter: query.filter, ..ViewQuery::default() };
            if let Err(error) = self.try_query(&query) {
                // Not even the filter runs: every part of it goes.
                let why = error.to_string();
                query = ViewQuery::default();
                drop_filters(&mut filters, &why, &mut skipped);
                if tree.take().is_some() {
                    skipped.push(Skipped::FilterTree(why));
                }
            }
        }

        self.editing = None;
        self.columns = columns;
        self.widths = widths;
        self.column_pins = Pins { leading, trailing };
        self.density = saved.density;
        self.sizing.flex = (saved.flex.iter())
            .filter(|(id, flex)| known(id) && flex.is_finite())
            .map(|(id, flex)| (id.clone(), flex.max(0.0)))
            .collect();
        self.sizing.fit_width = saved.fit_width;
        self.filter_row = saved.filter_row;
        self.restore_row_heights(&saved.row_heights, saved.row_rems);
        self.restore_wrapping(&saved.wrapped, saved.auto_row_heights);
        self.restore_style_rules(&saved.style_rules);
        self.restore_closed_groups(&saved.closed_groups);
        // A saved width stands for a column's fit to its text.
        if !saved.columns.is_empty() {
            let saved_ids = self.columns.iter().filter_map(|index| specs.get(*index));
            self.sizing.fitted_text.extend(saved_ids.map(|spec| spec.id.clone()));
        }
        self.sizing.fitted = None;
        self.column_filters = filters;
        let any = std::mem::take(&mut self.column_any);
        self.column_any = any.into_iter().filter(|id| self.column_sections(id).both()).collect();
        self.builder = tree;
        self.restore_filter_row_kinds(&saved.filter_row_operators);
        self.query = query;
        // The page as saved, its size held to bounds; a page past the
        // last moves to the last once the rows are known.
        self.restore_pages(saved.pages);
        // The selection and scroll are found in the rows as they are.
        self.rows_now(cx);
        self.selection = Selection::at(Cell::default());
        if let Some(active) = &saved.active {
            // On a pivot, the row by its keys when the view says them.
            let by_keys = match &saved.active_pivot_row {
                Some(row) if self.pivot.is_some() => {
                    Some(self.find_pivot_cell(row, &active.column))
                }
                _ => None,
            };
            match by_keys.unwrap_or_else(|| self.find_cell(active)) {
                Some(cell) => self.selection = Selection::at(cell),
                None => skipped.push(Skipped::Active),
            }
        }
        // The ranges selected, each found by its corners; the active
        // cell alone when none is.
        let mut lost = false;
        let mut ranges = Vec::with_capacity(saved.selection.len());
        for range in &saved.selection {
            match (self.find_cell(&range.anchor), self.find_cell(&range.head)) {
                (Some(anchor), Some(head)) => ranges.push(CellRange { anchor, head }),
                _ => lost = true,
            }
        }
        if !ranges.is_empty() {
            // An active cell that is gone goes to the last range's end.
            if skipped.contains(&Skipped::Active)
                && let Some(last) = ranges.last()
            {
                self.selection.active = last.head;
            }
            self.selection.ranges = ranges;
        }
        let rows = self.row_count();
        let top = saved.pinned_top.min(rows);
        self.row_pins = Pins { leading: top, trailing: saved.pinned_bottom.min(rows - top) };
        let anchor = saved.scroll_anchor.as_ref();
        match anchor.map(|cell| (cell, self.find_cell(cell))) {
            Some((cell, Some(_))) => {
                self.scroll_to_anchor(Some((cell.row, cell.column.clone())));
            }
            Some((_, None)) => {
                lost = true;
                self.scroll_to_anchor(None);
            }
            None => self.scroll_to_anchor(None),
        }
        if lost {
            skipped.push(Skipped::Selection);
        }
        self.hold_selection();
        cx.emit(GridEvent::ColumnsChanged);
        self.changed(cx);
        cx.emit(GridEvent::SelectionChanged);
        skipped
    }

    /// Where a cell held by ID is shown now, if it is: over a paged
    /// source, among the rows loaded.
    fn find_cell(&mut self, cell: &CellRef) -> Option<Cell> {
        let specs = self.table().specs();
        let column = self
            .columns
            .iter()
            .position(|index| specs.get(*index).is_some_and(|spec| spec.id == cell.column))?;
        Some(Cell { row: self.row_position(cell.row)?, column })
    }
}

/// Drops every column filter, saying why for each.
fn drop_filters(filters: &mut Vec<grid_core::ColumnFilter>, why: &str, skipped: &mut Vec<Skipped>) {
    for filter in filters.drain(..) {
        skipped.push(Skipped::ColumnFilter(filter.column, why.to_owned()));
    }
}
