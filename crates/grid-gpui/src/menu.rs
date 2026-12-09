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
use ui::{
    AnyElement, App, Context, DismissEvent, Entity, Focusable as _, MouseDownEvent, Pixels, Window,
    px,
};

use crate::actions::{
    BuildFilter, ClearColumnFilter, ClearFilters, ClearSort, Copy, Cut, DeleteRows, DismissFailure,
    FillDown, FilterColumn, FitColumn, HideColumn, InsertRowAbove, InsertRowBelow, OpenMenu, Paste,
    PinThroughColumn, ShowAllColumns, SortAscending, SortDescending, UnpinColumns,
};
use crate::placement::place;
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
            Hit::Outside => None,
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
    /// direction start scrolled out (`docs/requests.md`, G5).
    pub(crate) fn build_menu(
        view: &Entity<Self>,
        menu: PopupMenu,
        window: &Window,
        cx: &mut App,
    ) -> PopupMenu {
        let state = view.read(cx).state.clone();
        let failed = state.read(cx).active_failure().is_some();
        // The menu library keeps the theme's small spacing (8 points by
        // default) between a menu and each edge of the window, so the
        // menu may take the window's height less that gap above and below.
        let inset: Pixels = cx.theme().semantic_tokens().spacing.sm * 2.;
        let height = (window.viewport_size().height - inset).max(px(0.));
        let menu = view.read(cx).column_menu(menu.scrollable(true).max_h(height), cx);
        match failed {
            true => menu.separator().menu("Put back the saved value", Box::new(DismissFailure)),
            false => menu,
        }
    }

    fn column_menu(&self, menu: PopupMenu, cx: &App) -> PopupMenu {
        let column = self.menu_target(cx);
        let state = self.state.read(cx);
        let sorted = state.sorted(column);
        let (pins, _) = state.pins();
        let hidden = state.hidden_columns().len();
        let filtered =
            state.spec(column).is_some_and(|spec| state.column_filter(&spec.id).is_some());
        let any_filter = !state.column_filters().is_empty() || state.filter_tree().is_some();
        // A read-only table takes no new, deleted or filled rows; the
        // actions refuse from the keyboard too.
        let read_only = state.is_read_only();
        menu.action_context(self.focus.clone())
            .menu_with_check(
                "Sort ascending",
                sorted == Some(Direction::Ascending),
                Box::new(SortAscending),
            )
            .menu_with_check(
                "Sort descending",
                sorted == Some(Direction::Descending),
                Box::new(SortDescending),
            )
            .menu_with_disabled("Clear sort", Box::new(ClearSort), state.query().sort.is_empty())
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
            .menu("Fit column to its text", Box::new(FitColumn))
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
            .menu_with_disabled("Fill down", Box::new(FillDown), read_only)
    }

    pub(crate) fn sort_column(&mut self, to: Option<Direction>, cx: &mut Context<Self>) {
        let column = self.menu_target(cx);
        self.state.update(cx, |state, cx| state.sort(column, to, cx));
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

    pub(crate) fn show_all_columns(&mut self, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            let hidden: Vec<ColumnId> = state.hidden_columns();
            for id in hidden {
                let end = state.column_count();
                state.show_column(&id, end, cx);
            }
        });
    }

    /// Opens the menu from the keyboard, under the active cell, with
    /// its column entries for the active cell's column. Its entries
    /// act on the grid, and the keyboard comes back to the grid when it
    /// closes.
    pub(crate) fn open_key_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.menu_column = None;
        let view = cx.entity();
        // Built once this update is done: the menu reads the view.
        window.defer(cx, move |window, cx| {
            let reads = view.clone();
            let menu = PopupMenu::build(window, cx, move |menu, window, cx| {
                GridView::build_menu(&reads, menu, window, cx)
            });
            menu.focus_handle(cx).focus(window, cx);
            view.update(cx, |this, cx| {
                let closed =
                    cx.subscribe_in(&menu, window, |this, _, _: &DismissEvent, window, cx| {
                        this.key_menu = None;
                        // The menu gives the keyboard back to the grid,
                        // unless the entry chosen opened a panel that took
                        // it; only with nothing focused is it taken back.
                        if window.focused(cx).is_none() {
                            window.focus(&this.focus, cx);
                        }
                        cx.notify();
                    });
                // Focus taken elsewhere, by a click or by the host's own
                // code, closes it too.
                let handle = menu.focus_handle(cx);
                let left = cx.on_focus_out(&handle, window, |this, _, window, cx| {
                    // A window going to the back is no focus moved: the
                    // menu keeps the keyboard for when it comes back.
                    if !window.is_window_active() {
                        return;
                    }
                    this.key_menu = None;
                    cx.notify();
                });
                this.key_menu = Some((menu, [closed, left]));
                cx.notify();
            });
        });
    }

    /// The menu opened from the keyboard, hung under the active cell.
    pub(crate) fn key_menu_panel(&self, window: &Window, cx: &App) -> Option<AnyElement> {
        let (menu, _) = self.key_menu.as_ref()?;
        let active = self.state.read(cx).selection().active;
        // Under the active cell, or under the titles with no row to show.
        let titles = || {
            let grid = self.bounds();
            let header =
                self.frame.borrow().layout.as_ref().map_or(px(0.), |layout| px(layout.header));
            ui::Bounds::new(grid.origin, ui::size(grid.size.width, header))
        };
        let cell = self.cell_bounds(active.row, active.column).unwrap_or_else(titles);
        let spacing = cx.theme().semantic_tokens().spacing;
        let placement = place(cell, window.viewport_size(), spacing.xs, spacing.sm);
        Some(placement.hang(menu.clone()))
    }

    /// Whether the menu opened from the keyboard is open.
    pub fn is_key_menu_open(&self) -> bool {
        self.key_menu.is_some()
    }

    /// Answers the keys that open the menu.
    pub(crate) fn menu_actions<E: ui::InteractiveElement>(
        &self,
        grid: E,
        cx: &mut Context<Self>,
    ) -> E {
        grid.on_action(cx.listener(|this, _: &OpenMenu, window, cx| this.open_key_menu(window, cx)))
    }
}
