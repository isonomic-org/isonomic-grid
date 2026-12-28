// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The menu a secondary click opens: what to do with the column under
//! the pointer, and with the selected cells.
//!
//! Every entry is an action the view also answers from the keyboard or
//! from a host's own menus, so the menu holds no behavior of its own.

use grid_core::{ColumnId, Direction};
use grid_interact::Cell;
use grid_layout::Hit;
use ui::component::ActiveTheme as _;
use ui::component::menu::PopupMenu;
use ui::{App, Context, Entity, MouseDownEvent, Pixels, Window, px};

use crate::actions::{
    AddToSort, BuildFilter, ChangeColumnType, ClearColumnFilter, ClearFilters, ClearSort, Copy,
    CopyLoadFailure, Cut, DeleteColumn, DeleteRows, DismissFailure, FillDown, FilterColumn,
    FitAllColumns, FitColumn, FitRowsToText, HideColumn, HideRows, InsertColumn, InsertRowAbove,
    InsertRowBelow, KeepColumnsFitted, OpenMenu, Paste, PinThroughColumn, RemoveFromSort,
    RenameColumn, ShowAllColumns, ShowHiddenRows, SortAscending, SortDescending, UnpinColumns,
    WrapText,
};
use crate::view::GridView;

impl GridView {
    /// A press of the secondary button: remembers the column under it
    /// for the menu, and moves the selection to a cell outside it.
    pub(crate) fn secondary_press(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        self.menu_column = match self.hit(event.position) {
            Hit::Header { column } => Some(column),
            Hit::Cell { row, column } => {
                let cell = Cell { row, column };
                self.state.update(cx, |state, cx| {
                    if !state.is_group(row) && !state.selection().contains(cell) {
                        state.click(cell, false, false, cx);
                    }
                });
                Some(column)
            }
            _ => None,
        };
        cx.notify();
    }

    /// The column the menu's column entries act on: the one last
    /// pressed with the secondary button, else the active cell's.
    pub(crate) fn menu_target(&self, cx: &App) -> usize {
        let state = self.state.read(cx);
        let column = self.menu_column.unwrap_or(state.selection().active.column);
        column.min(state.column_count().saturating_sub(1))
    }

    /// Fills the menu for the column and cells it was opened over.
    ///
    /// The menu is shifted to stay inside the window on every edge; in
    /// a window shorter than the menu it is as tall as the window allows
    /// and scrolls, so that every entry can be reached. A scrolling menu
    /// opens with its checked entry at the top: on a sorted column in a
    /// window shorter than the menu, the entries above the sort
    /// direction start scrolled out.
    pub(crate) fn build_menu(
        view: &Entity<Self>,
        menu: PopupMenu,
        window: &Window,
        cx: &mut App,
    ) -> PopupMenu {
        let state = view.read(cx).state.clone();
        let failed = state.read(cx).active_failure().is_some();
        let load_failed = state.read(cx).load_failure().is_some();
        // The menu library keeps the theme's small spacing (8 points by
        // default) between a menu and each edge of the window, so the
        // menu may take the window's height less that gap above and below.
        let inset: Pixels = cx.theme().semantic_tokens().spacing.sm * 2.;
        let height = (window.viewport_size().height - inset).max(px(0.));
        let menu = view.read(cx).column_menu(menu.scrollable(true).max_h(height), cx);
        let menu = match failed {
            true => menu.separator().menu("Put back the saved value", Box::new(DismissFailure)),
            false => menu,
        };
        match load_failed {
            true => menu.separator().menu("Copy load error", Box::new(CopyLoadFailure)),
            false => menu,
        }
    }

    fn column_menu(&self, menu: PopupMenu, cx: &App) -> PopupMenu {
        let column = self.menu_target(cx);
        let state = self.state.read(cx);
        let sorted = state.sorted(column);
        // A column that cannot be sorted has its sort entries disabled.
        let fixed = !state.can_sort(column);
        let (pins, _) = state.pins();
        let hidden = state.hidden_columns().len();
        let filtered =
            state.spec(column).is_some_and(|spec| state.column_filter(&spec.id).is_some());
        let any_filter = !state.column_filters().is_empty() || state.filter_tree().is_some();
        // A read-only table takes no new, deleted or filled rows; the
        // actions refuse from the keyboard too.
        let read_only = state.is_read_only();
        menu.action_context(self.focus.clone())
            .menu_with_check_and_disabled(
                "Sort ascending",
                sorted == Some(Direction::Ascending),
                Box::new(SortAscending),
                fixed,
            )
            .menu_with_check_and_disabled(
                "Sort descending",
                sorted == Some(Direction::Descending),
                Box::new(SortDescending),
                fixed,
            )
            .menu_with_disabled("Add to sort", Box::new(AddToSort), fixed || sorted.is_some())
            .menu_with_disabled(
                "Remove from sort",
                Box::new(RemoveFromSort),
                fixed || sorted.is_none(),
            )
            .menu_with_disabled("Clear sort", Box::new(ClearSort), state.user_sort().is_empty())
            .separator()
            .menu("Filter column…", Box::new(FilterColumn))
            .menu_with_disabled("Clear column filter", Box::new(ClearColumnFilter), !filtered)
            .menu("Filter builder…", Box::new(BuildFilter))
            .menu_with_disabled("Clear all filters", Box::new(ClearFilters), !any_filter)
            .separator()
            .menu("Pin columns up to here", Box::new(PinThroughColumn))
            .menu_with_disabled(
                "Unpin columns",
                Box::new(UnpinColumns),
                pins.leading + pins.trailing == 0,
            )
            .separator()
            .menu_with_disabled(
                "Rename column…",
                Box::new(RenameColumn),
                !state.can_rename_column(column),
            )
            .menu_with_disabled(
                "Change type…",
                Box::new(ChangeColumnType),
                !state.can_edit_columns(),
            )
            .menu_with_disabled(
                "Insert column right…",
                Box::new(InsertColumn),
                !state.can_edit_columns(),
            )
            .menu_with_disabled(
                "Delete column…",
                Box::new(DeleteColumn),
                !state.can_edit_columns() || state.table().specs().len() < 2,
            )
            .menu("Fit column to its text", Box::new(FitColumn))
            .menu("Fit all columns to the width", Box::new(FitAllColumns))
            .menu_with_check(
                "Keep columns fitted to the width",
                state.fits_width(),
                Box::new(KeepColumnsFitted),
            )
            .menu_with_check("Wrap text", state.wraps(column), Box::new(WrapText))
            .menu_with_check(
                "Fit rows to their text",
                state.auto_row_heights(),
                Box::new(FitRowsToText),
            )
            .menu_with_disabled("Hide column", Box::new(HideColumn), state.column_count() < 2)
            .menu_with_disabled(
                if hidden == 1 { "Show the hidden column" } else { "Show hidden columns" },
                Box::new(ShowAllColumns),
                hidden == 0,
            )
            .separator()
            .menu("Cut", Box::new(Cut))
            .menu("Copy", Box::new(Copy))
            .menu_with_disabled("Paste", Box::new(Paste), read_only)
            .separator()
            .menu_with_disabled("Insert row above", Box::new(InsertRowAbove), read_only)
            .menu_with_disabled("Insert row below", Box::new(InsertRowBelow), read_only)
            .menu_with_disabled("Delete rows", Box::new(DeleteRows), read_only)
            .menu("Hide rows", Box::new(HideRows))
            .menu_with_disabled(
                "Show hidden rows",
                Box::new(ShowHiddenRows),
                state.hidden_count() == 0,
            )
            .menu_with_disabled("Fill down", Box::new(FillDown), read_only)
    }

    pub(crate) fn sort_column(&mut self, to: Option<Direction>, cx: &mut Context<Self>) {
        let column = self.menu_target(cx);
        self.state.update(cx, |state, cx| state.sort(column, to, cx));
    }

    /// Adds the menu's column to the sort, or takes it out.
    pub(crate) fn sort_key(&mut self, add: bool, cx: &mut Context<Self>) {
        let column = self.menu_target(cx);
        self.state.update(cx, |state, cx| match add {
            true => state.add_sort_key(column, cx),
            false => state.remove_from_sort(column, cx),
        });
    }

    pub(crate) fn pin_through_column(&mut self, cx: &mut Context<Self>) {
        let column = self.menu_target(cx);
        self.state.update(cx, |state, cx| {
            let (pins, _) = state.pins();
            state.pin_columns(column + 1, pins.trailing, cx);
        });
    }

    pub(crate) fn unpin_columns(&mut self, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| state.pin_columns(0, 0, cx));
    }

    pub(crate) fn hide_menu_column(&mut self, cx: &mut Context<Self>) {
        let column = self.menu_target(cx);
        self.menu_column = None;
        self.state.update(cx, |state, cx| state.hide_column(column, cx));
    }

    /// Wraps the menu's column's text, or puts it back on one line.
    pub(crate) fn wrap_menu_column(&mut self, cx: &mut Context<Self>) {
        let column = self.menu_target(cx);
        self.menu_column = None;
        self.state.update(cx, |state, cx| {
            let Some(id) = state.spec(column).map(|spec| spec.id.clone()) else { return };
            let wrap = !state.column_wraps(&id);
            state.set_column_wrap(id, wrap, cx);
        });
    }

    pub(crate) fn show_all_columns(&mut self, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            let hidden: Vec<ColumnId> = state.hidden_columns();
            for id in hidden {
                let end = state.column_count();
                state.show_column(&id, end, cx);
            }
        });
    }

    /// Opens the menu from the keyboard, under the active cell (under
    /// the titles with no row to show), with its column entries for the
    /// active cell's column: the same menu a secondary click opens,
    /// which takes the keyboard and gives it back when it closes.
    pub(crate) fn open_key_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu_column = None;
        let active = self.state.read(cx).selection().active;
        let at = match self.cell_bounds(active.row, active.column) {
            Some(cell) => cell.bottom_left(),
            None => {
                let header =
                    self.frame.borrow().layout.as_ref().map_or(0.0, |layout| layout.header);
                self.bounds().origin + ui::point(px(0.), px(header))
            }
        };
        self.menu_handle.open_at(at, window, cx);
    }

    /// Closes the menu whenever the grid takes focus while it is open,
    /// as when the host focuses the grid in code: the menu would
    /// otherwise stay drawn without the keyboard. Watched once.
    pub(crate) fn watch_menu_focus(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu_focus.is_some() {
            return;
        }
        let focus = self.focus.clone();
        self.menu_focus = Some(cx.on_focus(&focus, window, |this, window, cx| {
            this.menu_handle.close(window, cx);
        }));
    }

    /// Whether the menu is open, opened from the keyboard or by a
    /// secondary click.
    pub fn is_key_menu_open(&self) -> bool {
        self.menu_handle.is_open()
    }

    /// Answers the keys that open the menu.
    pub(crate) fn menu_actions<E: ui::InteractiveElement>(
        &self,
        grid: E,
        cx: &mut Context<Self>,
    ) -> E {
        grid.on_action(cx.listener(|this, _: &OpenMenu, window, cx| this.open_key_menu(window, cx)))
    }

    /// Answers the actions on columns: pin, hide, show, fit, insert,
    /// delete, and the column panel.
    pub(crate) fn column_actions<E: ui::InteractiveElement>(
        &self,
        grid: E,
        cx: &mut Context<Self>,
    ) -> E {
        grid.on_action(cx.listener(|this, _: &PinThroughColumn, _, cx| this.pin_through_column(cx)))
            .on_action(cx.listener(|this, _: &UnpinColumns, _, cx| this.unpin_columns(cx)))
            .on_action(cx.listener(|this, _: &HideColumn, _, cx| this.hide_menu_column(cx)))
            .on_action(cx.listener(|this, _: &WrapText, _, cx| this.wrap_menu_column(cx)))
            .on_action(cx.listener(|this, _: &FitRowsToText, _, cx| {
                this.state.update(cx, |state, cx| {
                    state.set_auto_row_heights(!state.auto_row_heights(), cx)
                })
            }))
            .on_action(cx.listener(|this, _: &ShowAllColumns, _, cx| this.show_all_columns(cx)))
            .on_action(cx.listener(|this, _: &FitAllColumns, _, cx| {
                this.state.update(cx, |state, cx| state.fit_to_width(cx))
            }))
            .on_action(cx.listener(|this, _: &KeepColumnsFitted, _, cx| {
                this.state.update(cx, |state, cx| state.set_fit_width(!state.fits_width(), cx))
            }))
            .on_action(cx.listener(|this, _: &crate::ToggleColumnPanel, window, cx| {
                this.toggle_column_panel(window, cx)
            }))
    }
}
