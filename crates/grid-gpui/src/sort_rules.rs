// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the view lets a person sort: columns marked not sortable
//! (`ColumnSpec::sortable`) and the columns of fixed keys are never
//! sorted from a title or the menu, and sorting can be off for the
//! whole grid. Fixed keys lead every sort the view sets.

use grid_core::{ColumnId, SortKey};
use ui::Context;

use crate::sorting::dedup;
use crate::state::GridState;

impl GridState {
    /// Whether a click on a shown column's title, and the menu's sort
    /// entries, sort by it: sorting is on, the column is sortable and
    /// is not the column of a fixed key.
    pub fn can_sort(&self, column: usize) -> bool {
        self.sortable_id(column).is_some()
    }

    pub(crate) fn sortable_id(&self, column: usize) -> Option<ColumnId> {
        let spec = self.spec(column)?;
        let sortable = self.table().can_sort_by(&spec.id);
        (!self.sorting.off && sortable && !self.is_fixed(&spec.id)).then(|| spec.id.clone())
    }

    pub(crate) fn is_fixed(&self, id: &ColumnId) -> bool {
        self.sorting.fixed.iter().any(|key| &key.column == id)
    }

    /// The fixed keys, then the given ones, each column once; on a
    /// pivot, after the key that keeps the totals last.
    pub(crate) fn compose_sort(&self, sort: Vec<SortKey>) -> Vec<SortKey> {
        let fixed = self.sorting.fixed.iter().cloned();
        self.totals_last(dedup(fixed.chain(sort).collect()))
    }

    /// Turns sorting from the titles and the menu on or off for the
    /// whole grid. Off, a title click does nothing, the menu's sort
    /// entries are disabled and titles show the arrow cursor; the
    /// sort already set stays, and a host may still set one.
    pub fn set_sorting_enabled(&mut self, enabled: bool, cx: &mut Context<Self>) {
        self.sorting.off = !enabled;
        cx.notify();
    }

    /// Whether sorting from the titles and the menu is on.
    pub fn sorting_enabled(&self) -> bool {
        !self.sorting.off
    }

    /// Keys that always lead the sort, ahead of any the person sets,
    /// and that the titles and the menu cannot change or remove. Keys
    /// on columns the table lacks or that cannot be sorted are left
    /// out. In a grouped view they order rows within each group. No
    /// keys takes the fixed sort away and keeps the rest.
    pub fn set_fixed_sort(&mut self, keys: Vec<SortKey>, cx: &mut Context<Self>) {
        let table = self.table();
        let usable = |key: &SortKey| {
            let index = table.column_index(&key.column);
            index.and_then(|index| table.specs().get(index)).is_some_and(|spec| spec.sortable)
        };
        let keys: Vec<SortKey> = dedup(keys.into_iter().filter(usable).collect());
        let user = self.user_sort();
        self.sorting.fixed = keys;
        self.set_sort(user, cx);
    }

    /// The keys that always lead the sort.
    pub fn fixed_sort(&self) -> &[SortKey] {
        &self.sorting.fixed
    }
}
