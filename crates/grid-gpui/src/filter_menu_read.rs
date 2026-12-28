// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a host reads of the open filter menu.

use crate::filter_menu::{CHECKLIST_ROWS, value_label};
use crate::view::GridView;

impl GridView {
    /// Whether the open menu waits for a paged source's values.
    pub fn filter_menu_waiting(&self) -> bool {
        self.filter_menu.as_ref().is_some_and(|menu| menu.waiting)
    }

    /// Why the open menu lists no values, when they cannot be had.
    pub fn filter_menu_unlisted(&self) -> Option<String> {
        self.filter_menu.as_ref()?.unlisted.clone()
    }

    /// The column whose filter menu is open.
    pub fn filter_menu_column(&self) -> Option<usize> {
        self.filter_menu.as_ref().map(|menu| menu.column)
    }

    /// Why the open menu's condition was refused, if it was.
    pub fn filter_menu_error(&self) -> Option<String> {
        self.filter_menu.as_ref()?.error.clone()
    }

    /// The checklist of the open menu: each value's label, the rows it
    /// keeps among those the other filters keep, and whether it is
    /// checked.
    pub fn filter_menu_values(&self) -> Vec<(String, usize, bool)> {
        let Some(menu) = &self.filter_menu else { return Vec::new() };
        let listed = menu.listed().into_iter().take(CHECKLIST_ROWS);
        listed
            .map(|(value, count)| {
                (value_label(&value, &menu.spec), count, menu.checklist.checked(&value))
            })
            .collect()
    }
}
