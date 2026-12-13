// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The grid driven only by what its window says about itself: parts
//! found by ID, role and name, pressed where they are drawn, and read
//! back the same way, as a test on another system or an agent would.

extern crate ui as gpui;

mod common;

use common::{keys, open, settle};
use ui::test::{TestQueryExt as _, TestWindowExt as _};
use ui::{Role, TestAppContext, VisualTestContext};

fn value(cx: &mut VisualTestContext, label: &str) -> String {
    cx.update(|window, _| window.find_by_label(label).value().unwrap_or_default().to_owned())
}

#[ui::test]
fn the_grid_and_its_bars_are_found_by_role_and_name(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 20);
    // As when assistive technology is listening: the grid says its
    // active cell as its value.
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    settle(cx);
    cx.update(|window, _| {
        let grid = window.find_by_label("Table");
        assert_eq!(grid.role(), Some(Role::Group));
        assert!(grid.visible());
        assert!(window.try_find("grid-search").is_none(), "no search bar until asked");
        let rows = window.find("grid-status-rows");
        assert_eq!(rows.role(), Some(Role::Status));
    });
    assert_eq!(value(cx, "Rows"), "20 rows");

    // The search bar: found, typed into, and its effect read back.
    keys(cx, "secondary-f");
    cx.update(|window, _| {
        assert_eq!(window.find("grid-search").role(), Some(Role::Search));
        let field = window.find_by_label("Search rows");
        assert_eq!(field.role(), Some(Role::TextInput));
        assert_eq!(field.focused(), Some(true), "the field has the keys");
    });
    cx.update(|window, cx| window.input("apps", cx));
    settle(cx);
    assert_eq!(value(cx, "Search rows"), "apps");
    assert_eq!(value(cx, "Rows"), "7 of 20 rows");
    keys(cx, "escape");
    cx.update(|window, _| assert!(window.try_find("grid-search").is_none()));

    // The find bar: its buttons pressed by ID.
    keys(cx, "secondary-shift-f");
    cx.update(|window, cx| {
        assert_eq!(window.find("grid-find").role(), Some(Role::Search));
        window.input("row 00001", cx);
    });
    settle(cx);
    let table = value(cx, "Table");
    cx.update(|window, cx| window.click("find-next", cx));
    settle(cx);
    let next = value(cx, "Table");
    assert_ne!(table, next, "the next match is the active cell, said as the grid's value");
    assert!(next.contains("row 00001"), "{next}");
    cx.update(|window, cx| window.click("find-close", cx));
    settle(cx);
    cx.update(|window, _| assert!(window.try_find("grid-find").is_none()));
}

#[ui::test]
fn the_selections_figures_and_the_menu_are_read_by_name(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 10);
    // N holds 10 down to 1: the first three rows sum to 27.
    keys(cx, "right right shift-down shift-down");
    let figures = value(cx, "Selection");
    assert!(figures.contains("Sum: 27"), "{figures}");

    keys(cx, "shift-f10");
    let entry = cx.update(|window, _| {
        assert!(!window.find_all_by_role(Role::Menu).is_empty(), "a menu is open");
        let entry = window.find_by_label("Sort descending");
        assert_eq!(entry.role(), Some(Role::MenuItem));
        entry.bounds().center()
    });
    cx.simulate_click(entry, ui::Modifiers::none());
    settle(cx);
    cx.update(|window, _| assert!(window.find_all_by_role(Role::Menu).is_empty()));
    let sorted = view.read_with(cx, |view, cx| view.state().read(cx).sorted(2));
    assert_eq!(sorted, Some(grid_core::Direction::Descending));
}
