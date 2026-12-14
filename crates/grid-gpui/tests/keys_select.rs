// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The keys that grow a range one step, a page or to the row's end,
//! the menu key, and clearing one column's filter from the menu, in a
//! headless window.

extern crate ui as gpui;

mod common;

use common::{active, click, keys, next_frames, open, settle};
use grid_core::{ColumnId, Condition, Value};
use grid_gpui::GridView;
use grid_interact::Cell;
use ui::test::TestQueryExt as _;
use ui::{
    Entity, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, Role, TestAppContext,
    VisualTestContext,
};

fn range(view: &Entity<GridView>, cx: &mut VisualTestContext) -> ((usize, usize), (usize, usize)) {
    let selection = view.read_with(cx, |view, cx| view.state().read(cx).selection().clone());
    let last = selection.ranges.last().copied().unwrap();
    (last.rows(), last.columns())
}

#[ui::test]
fn shift_with_arrows_home_and_end_grows_the_range(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 50);
    click(&view, cx, 4, 1, Modifiers::none());
    keys(cx, "shift-right");
    assert_eq!(range(&view, cx), ((4, 4), (1, 2)));
    keys(cx, "shift-right");
    assert_eq!(range(&view, cx), ((4, 4), (1, 2)), "the last column stops it");
    keys(cx, "shift-left shift-left");
    assert_eq!(range(&view, cx), ((4, 4), (0, 1)), "back past the anchor");
    keys(cx, "shift-end");
    assert_eq!(range(&view, cx), ((4, 4), (1, 2)));
    keys(cx, "shift-home");
    assert_eq!(range(&view, cx), ((4, 4), (0, 1)));
    assert_eq!(active(&view, cx), Cell { row: 4, column: 1 }, "the active cell stays put");
}

#[ui::test]
fn shift_with_page_keys_grows_the_range_a_screen_at_a_time(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 2_000);
    click(&view, cx, 2, 0, Modifiers::none());
    let shown = view.read_with(cx, |view, _| view.visible_rows().len());
    keys(cx, "shift-pagedown");
    let ((top, bottom), columns) = range(&view, cx);
    assert_eq!((top, columns), (2, (0, 0)));
    assert!(bottom > 2 + shown / 2, "a page down: {bottom} with {shown} rows shown");
    let rows = view.read_with(cx, |view, _| view.visible_rows());
    assert!(rows.contains(&bottom), "the range's end is scrolled into view: {rows:?}");
    keys(cx, "shift-pagedown");
    let ((_, further), _) = range(&view, cx);
    assert!(further > bottom, "another page: {further}");
    keys(cx, "shift-pageup shift-pageup");
    assert_eq!(range(&view, cx), ((2, 2), (0, 0)), "back up to the anchor");
    keys(cx, "shift-pageup");
    assert_eq!(range(&view, cx).0, (0, 2), "up past the anchor stops at the top");
    assert_eq!(active(&view, cx), Cell { row: 2, column: 0 });
}

#[ui::test]
fn the_menu_key_opens_the_menu_and_escape_closes_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 20);
    keys(cx, "down right");
    keys(cx, "menu");
    assert!(view.read_with(cx, |view, _| view.is_key_menu_open()));
    keys(cx, "escape");
    assert!(!view.read_with(cx, |view, _| view.is_key_menu_open()));
    keys(cx, "down");
    assert_eq!(active(&view, cx), Cell { row: 2, column: 1 }, "the grid has the keys back");
}

#[ui::test]
fn clearing_a_columns_filter_leaves_the_others(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30);
    let filter = |view: &Entity<GridView>, cx: &mut VisualTestContext, column: &str, condition| {
        view.update(cx, |view, cx| {
            view.state().update(cx, |state, cx| {
                state.set_column_filter(&ColumnId::new(column), Some(condition), cx)
            })
        });
        settle(cx);
    };
    filter(&view, cx, "team", Condition::Equals(Value::text("core")));
    filter(&view, cx, "n", Condition::AtMost(Value::Int(15)));
    let count = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        view.update(cx, |view, cx| view.state().update(cx, |state, _| state.row_count()))
    };
    assert_eq!(count(&view, cx), 5, "core rows with N at most 15");

    // The menu's entry acts on the active cell's column: Team.
    click(&view, cx, 0, 1, Modifiers::none());
    let at = view.read_with(cx, |view, _| view.cell_bounds(0, 1)).unwrap().center();
    cx.simulate_event(MouseDownEvent {
        position: at,
        button: MouseButton::Right,
        click_count: 1,
        ..Default::default()
    });
    cx.simulate_event(MouseUpEvent {
        position: at,
        button: MouseButton::Right,
        ..Default::default()
    });
    settle(cx);
    next_frames(cx);
    let entry = cx.update(|window, _| {
        let items = window.find_all_by_role(Role::MenuItem);
        let found = items.iter().find(|item| item.label() == Some("Clear column filter"));
        found.map(|item| item.bounds().center())
    });
    cx.simulate_click(entry.expect("the menu has Clear column filter"), Modifiers::none());
    settle(cx);
    let filtered = |view: &Entity<GridView>, cx: &mut VisualTestContext, column: &str| {
        view.read_with(cx, |view, cx| {
            view.state().read(cx).column_filter(&ColumnId::new(column)).is_some()
        })
    };
    assert!(!filtered(&view, cx, "team"), "Team's filter is cleared");
    assert!(filtered(&view, cx, "n"), "N's filter stays");
    assert_eq!(count(&view, cx), 15, "every team, N at most 15");
}
