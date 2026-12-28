// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which columns show, in what order, and what is pinned. Positions
//! here count the columns shown, left to right.

use grid_core::{ColumnId, Direction, SortKey};
use grid_layout::Pins;
use ui::Context;

use crate::state::{GridEvent, GridState};

impl GridState {
    pub(crate) fn columns_changed(&mut self, cx: &mut Context<Self>) {
        let count = self.columns.len();
        self.column_pins.leading = self.column_pins.leading.min(count);
        self.column_pins.trailing = self.column_pins.trailing.min(count - self.column_pins.leading);
        // The selection is held by column ID, so it goes with its columns.
        self.restore_selection();
        self.follow_edit();
        cx.emit(GridEvent::ColumnsChanged);
        cx.notify();
    }

    /// The columns shown, in order.
    pub fn shown_columns(&self) -> Vec<ColumnId> {
        let specs = self.table().specs();
        self.columns.iter().filter_map(|index| Some(specs.get(*index)?.id.clone())).collect()
    }

    /// The table's columns that are not shown, in the table's order.
    pub fn hidden_columns(&self) -> Vec<ColumnId> {
        let specs = self.table().specs();
        (0..specs.len())
            .filter(|index| !self.columns.contains(index) && !self.is_pivot_parent(*index))
            .filter(|index| !self.held_by_group(*index) && !self.is_folded(*index))
            .map(|index| specs[index].id.clone())
            .collect()
    }

    /// The direction the view sorts a shown column in, if it does.
    pub fn sorted(&self, column: usize) -> Option<Direction> {
        let id = &self.spec(column)?.id;
        self.query().sort.iter().find(|key| &key.column == id).map(|key| key.direction)
    }

    /// Sorts by one shown column in a direction, or by nothing.
    /// Fixed keys stay ahead of it; a column that cannot be sorted
    /// (see [`GridState::can_sort`]) is not.
    pub fn sort(&mut self, column: usize, to: Option<Direction>, cx: &mut Context<Self>) {
        let id = self.sortable_id(column);
        let sort = match (id, to) {
            (Some(id), Some(direction)) => vec![SortKey { column: id, direction }],
            (_, None) => Vec::new(),
            (None, Some(_)) => return,
        };
        self.set_sort(sort, cx);
    }

    /// Moves a shown column to another place among them.
    pub fn move_column(&mut self, from: usize, to: usize, cx: &mut Context<Self>) {
        let count = self.columns.len();
        if from >= count || to >= count || from == to {
            return;
        }
        let column = self.columns.remove(from);
        self.columns.insert(to, column);
        let width = self.widths.remove(from);
        self.widths.insert(to, width);
        self.columns_changed(cx);
    }

    /// Hides a shown column. The last one stays.
    pub fn hide_column(&mut self, column: usize, cx: &mut Context<Self>) {
        if column >= self.columns.len() || self.columns.len() == 1 {
            return;
        }
        self.columns.remove(column);
        self.widths.remove(column);
        // A closed group left showing nothing keeps a column.
        self.settle_groups();
        self.columns_changed(cx);
    }

    /// Whether a column is a pivot's column of parents, which a grid on
    /// the pivot never shows.
    pub(crate) fn is_pivot_parent(&self, index: usize) -> bool {
        self.pivot.is_some()
            && self.table().specs().get(index).is_some_and(|spec| {
                [crate::PIVOT_PARENT, crate::PIVOT_TOTALS].contains(&spec.id.as_str())
            })
    }

    /// Shows a hidden column at a place among the shown ones, at its
    /// starting width. Nothing happens for a column already shown, one
    /// the table does not have, or a pivot's column of parents.
    pub fn show_column(&mut self, id: &ColumnId, at: usize, cx: &mut Context<Self>) {
        let Some(index) = self.table().column_index(id) else { return };
        if self.columns.contains(&index) || self.is_pivot_parent(index) {
            return;
        }
        let at = at.min(self.columns.len());
        self.columns.insert(at, index);
        let width = self.start_width(index);
        self.widths.insert(at, width);
        // A column a closed group kept goes once the group shows another.
        self.settle_groups();
        self.columns_changed(cx);
    }

    /// How many columns and rows are pinned at each end.
    pub fn pins(&self) -> (Pins, Pins) {
        (self.column_pins, self.row_pins)
    }

    /// Pins columns at the left and the right. More than there are
    /// columns pins them all, left first.
    pub fn pin_columns(&mut self, leading: usize, trailing: usize, cx: &mut Context<Self>) {
        let count = self.columns.len();
        let leading = leading.min(count);
        let pins = Pins { leading, trailing: trailing.min(count - leading) };
        if self.column_pins != pins {
            self.column_pins = pins;
            cx.emit(GridEvent::ColumnsChanged);
        }
        cx.notify();
    }

    /// Pins rows at the top and the bottom of the rows now shown.
    pub fn pin_rows(&mut self, leading: usize, trailing: usize, cx: &mut Context<Self>) {
        let count = self.row_count();
        let leading = leading.min(count);
        self.row_pins = Pins { leading, trailing: trailing.min(count - leading) };
        cx.notify();
    }
}
