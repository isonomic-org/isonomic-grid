// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The column panel, used with the pointer and the keyboard in a
//! headless window.

extern crate ui as gpui;

mod common;

use common::{keys, open, open_table, settle};
use grid_core::{ColumnId, ColumnSpec, ColumnType, Table, Value};
use grid_gpui::{GridView, PinSide};
use ui::{
    Entity, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, TestAppContext,
    VisualTestContext,
};

fn press(cx: &mut VisualTestContext, selector: &str) {
    let selector = selector.to_owned();
    let bounds = cx.debug_bounds(Box::leak(selector.clone().into_boxed_str()));
    let bounds = bounds.unwrap_or_else(|| panic!("{selector} is not drawn"));
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
    cx.simulate_click(bounds.center(), Modifiers::default());
    settle(cx);
}

fn shown(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |view, cx| {
        view.state().read(cx).shown_columns().iter().map(|id| id.as_str().to_owned()).collect()
    })
}

fn listed(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<(String, bool)> {
    view.read_with(cx, |view, cx| {
        view.column_panel_listed(cx)
            .into_iter()
            .map(|column| (column.title, column.shown_at.is_some()))
            .collect()
    })
}

fn entry(title: &str, shown: bool) -> (String, bool) {
    (title.to_owned(), shown)
}

fn notice(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |view, _| view.column_panel_notice())
}

#[ui::test]
fn the_panel_shows_and_hides_columns_in_place(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    keys(cx, "secondary-alt-c");
    assert!(view.read_with(cx, |view, _| view.column_panel_open()));
    assert!(cx.debug_bounds("column-panel").is_some());
    assert_eq!(listed(&view, cx), [entry("Name", true), entry("Team", true), entry("N", true)]);

    // Unchecking Team hides it; it stays in its place in the list, and
    // checking it puts it back between Name and N.
    press(cx, "panel-show-1");
    assert_eq!(shown(&view, cx), ["name", "n"]);
    assert_eq!(listed(&view, cx), [entry("Name", true), entry("Team", false), entry("N", true)]);
    press(cx, "panel-show-1");
    assert_eq!(shown(&view, cx), ["name", "team", "n"]);

    // Clear all keeps one shown and says so; the last box refuses.
    press(cx, "panel-none");
    assert_eq!(shown(&view, cx), ["name"]);
    assert!(notice(&view, cx).is_some());
    press(cx, "panel-show-0");
    assert_eq!(shown(&view, cx), ["name"], "the last shown column stays");
    press(cx, "panel-all");
    assert_eq!(shown(&view, cx), ["name", "team", "n"]);

    // Escape closes it and gives the keyboard back to the cells.
    press(cx, "panel-search");
    keys(cx, "escape");
    assert!(!view.read_with(cx, |view, _| view.column_panel_open()));
    assert!(cx.debug_bounds("column-panel").is_none());
}

#[ui::test]
fn searching_narrows_the_list_by_name(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    keys(cx, "secondary-alt-c");
    cx.simulate_input("NA");
    settle(cx);
    assert_eq!(listed(&view, cx), [entry("Name", true)]);
}

#[ui::test]
fn the_keyboard_moves_and_hides_columns(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    keys(cx, "secondary-alt-c");
    press(cx, "panel-handle-2");
    keys(cx, "alt-up");
    assert_eq!(shown(&view, cx), ["name", "n", "team"]);
    assert_eq!(notice(&view, cx).as_deref(), Some("N moved to 2 of 3"));
    keys(cx, "alt-up");
    assert_eq!(shown(&view, cx), ["n", "name", "team"]);
    keys(cx, "down space");
    assert_eq!(shown(&view, cx), ["n", "team"], "space hides the current column");
}

#[ui::test]
fn dragging_a_handle_reorders_and_groups(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    keys(cx, "secondary-alt-c");
    let drag = |cx: &mut VisualTestContext, from: &'static str, to: &'static str| {
        let from = cx.debug_bounds(from).unwrap().center();
        let to = cx.debug_bounds(to).unwrap().center();
        let left = MouseButton::Left;
        cx.simulate_event(MouseDownEvent {
            position: from,
            button: left,
            click_count: 1,
            ..Default::default()
        });
        for step in 1..=4 {
            let at = from + (to - from) * (step as f32 / 4.0);
            cx.simulate_event(MouseMoveEvent {
                position: at,
                pressed_button: Some(left),
                ..Default::default()
            });
        }
        cx.simulate_event(MouseUpEvent { position: to, button: left, ..Default::default() });
        settle(cx);
    };
    // Team's handle dropped on Name's row puts Team first.
    drag(cx, "panel-handle-1", "panel-row-0");
    assert_eq!(shown(&view, cx), ["team", "name", "n"]);
    // A handle dropped on the grouping area groups by that column.
    drag(cx, "panel-handle-0", "panel-groups");
    let grouped = view.read_with(cx, |view, cx| view.state().read(cx).query().group_by.clone());
    assert_eq!(grouped, [ColumnId::new("team")]);
    press(cx, "panel-ungroup-0");
    let grouped = view.read_with(cx, |view, cx| view.state().read(cx).query().group_by.clone());
    assert!(grouped.is_empty());
}

#[ui::test]
fn pins_and_groups_from_the_buttons(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    keys(cx, "secondary-alt-c");
    let pins = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        let (pins, _) = view.read_with(cx, |view, cx| view.state().read(cx).pins());
        (pins.leading, pins.trailing)
    };
    let side = |view: &Entity<GridView>, cx: &mut VisualTestContext, id: &str| {
        view.read_with(cx, |view, cx| {
            view.column_panel_columns(cx).into_iter().find(|c| c.id.as_str() == id).unwrap().pinned
        })
    };
    // N pinned at the leading edge moves to the front and is pinned.
    press(cx, "panel-pin-leading-2");
    assert_eq!(shown(&view, cx), ["n", "name", "team"]);
    assert_eq!(pins(&view, cx), (1, 0));
    assert_eq!(side(&view, cx, "n"), PinSide::Leading);
    // Name, now second, pinned at the trailing edge goes last.
    press(cx, "panel-pin-trailing-1");
    assert_eq!(shown(&view, cx), ["n", "team", "name"]);
    assert_eq!(pins(&view, cx), (1, 1));
    // Pressed again it unpins and stays at the edge of the scrolling ones.
    press(cx, "panel-pin-trailing-2");
    assert_eq!(pins(&view, cx), (1, 0));
    assert_eq!(side(&view, cx, "name"), PinSide::None);
    press(cx, "panel-pin-leading-0");
    assert_eq!(pins(&view, cx), (0, 0));

    press(cx, "panel-group-1");
    let grouped = view.read_with(cx, |view, cx| view.state().read(cx).query().group_by.clone());
    assert_eq!(grouped, [ColumnId::new("team")]);
}

#[ui::test]
fn two_thousand_columns_make_only_the_rows_in_view(cx: &mut TestAppContext) {
    let specs = (0..2000)
        .map(|index| {
            ColumnSpec::new(&format!("c{index}"), &format!("Column {index}"), ColumnType::Int)
        })
        .collect();
    let mut table = Table::new(specs);
    table.push(&vec![Value::Int(1); 2000]).unwrap();
    let (view, cx) = open_table(cx, table);
    keys(cx, "secondary-alt-c");
    assert_eq!(view.read_with(cx, |view, cx| view.column_panel_columns(cx).len()), 2000);
    assert!(cx.debug_bounds("panel-row-0").is_some());
    assert!(cx.debug_bounds("panel-row-1999").is_none(), "rows out of view are not made");
}
