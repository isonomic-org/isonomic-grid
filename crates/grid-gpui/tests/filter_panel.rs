// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The side panel's filter tab in a headless window.

extern crate ui as gpui;

mod common;

use common::{keys, open, open_table, settle};
use grid_core::{ColumnId, ColumnSpec, ColumnType, Condition, Table, Value};
use grid_gpui::{GridView, PanelTab};
use ui::{
    Entity, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, TestAppContext,
    VisualTestContext, px,
};

fn press(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is not drawn"));
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
    cx.simulate_click(bounds.center(), Modifiers::default());
    settle(cx);
}

fn listed(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |view, cx| {
        view.filter_panel_columns(cx).into_iter().map(|column| column.label()).collect()
    })
}

fn set(view: &Entity<GridView>, cx: &mut VisualTestContext, id: &str, condition: Condition) {
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            assert!(state.set_column_filter(&ColumnId::new(id), Some(condition), cx))
        })
    });
    settle(cx);
}

fn filters(view: &Entity<GridView>, cx: &mut VisualTestContext) -> usize {
    view.read_with(cx, |view, cx| view.state().read(cx).column_filters().len())
}

#[ui::test]
fn the_panel_lists_every_column_filtered_first(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    keys(cx, "secondary-alt-f");
    assert_eq!(view.read_with(cx, |view, _| view.panel_tab()), Some(PanelTab::Filters));
    assert!(cx.debug_bounds("filter-panel").is_some());
    assert_eq!(listed(&view, cx), ["Name", "Team", "N"]);

    set(&view, cx, "n", Condition::Greater(Value::Int(9)));
    // A hidden column is still listed, marked hidden, its filter kept.
    set(&view, cx, "team", Condition::InSet(vec![Value::text("core")]));
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.hide_column(1, cx)));
    settle(cx);
    assert_eq!(listed(&view, cx), ["N, filtered", "Team, filtered, hidden", "Name"]);
    let summary = view.read_with(cx, |view, cx| view.filter_panel_columns(cx)[0].summary.clone());
    assert_eq!(summary, "Greater than 9");

    // A hidden column has no menu to open; pressing N opens the same filter menu its title does.
    press(cx, "filter-panel-edit-1");
    assert_eq!(view.read_with(cx, |view, _| view.filter_menu_column()), None);
    press(cx, "filter-panel-edit-0");
    assert_eq!(view.read_with(cx, |view, _| view.filter_menu_column()), Some(1));
    keys(cx, "escape");

    // One column's clear, then clear all.
    press(cx, "filter-panel-clear-0");
    assert_eq!(filters(&view, cx), 1);
    press(cx, "filter-panel-clear-all");
    assert_eq!(filters(&view, cx), 0);

    // The column key goes to the other tab; the filter key closes it.
    keys(cx, "secondary-alt-c");
    assert_eq!(view.read_with(cx, |view, _| view.panel_tab()), Some(PanelTab::Columns));
    keys(cx, "secondary-alt-f secondary-alt-f");
    assert_eq!(view.read_with(cx, |view, _| view.panel_tab()), None);
}

#[ui::test]
fn searching_finds_columns_by_name(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    keys(cx, "secondary-alt-f");
    cx.simulate_input("ea");
    settle(cx);
    assert_eq!(listed(&view, cx), ["Team"]);
}

#[ui::test]
fn the_edge_drags_the_width(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    keys(cx, "secondary-alt-f");
    let edge = cx.debug_bounds("panel-resize").unwrap().center();
    let panel = cx.debug_bounds("filter-panel").unwrap();
    let left = MouseButton::Left;
    cx.simulate_event(MouseDownEvent {
        position: edge,
        button: left,
        click_count: 1,
        ..Default::default()
    });
    let to = edge - ui::point(px(40.), px(0.));
    for step in 1..=4 {
        let at = edge + (to - edge) * (step as f32 / 4.0);
        cx.simulate_event(MouseMoveEvent {
            position: at,
            pressed_button: Some(left),
            ..Default::default()
        });
    }
    cx.simulate_event(MouseUpEvent { position: to, button: left, ..Default::default() });
    settle(cx);
    let width = view.read_with(cx, |view, _| view.panel_width()).expect("dragged");
    assert!((width - (panel.right() - to.x)).abs() < px(1.), "{width:?}");
    assert!(cx.debug_bounds("filter-panel").unwrap().size.width > panel.size.width);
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
    keys(cx, "secondary-alt-f");
    assert_eq!(view.read_with(cx, |view, cx| view.filter_panel_columns(cx).len()), 2000);
    assert!(cx.debug_bounds("filter-panel-row-0").is_some());
    assert!(cx.debug_bounds("filter-panel-row-1999").is_none());
}

fn in_panel(view: &Entity<GridView>, cx: &mut VisualTestContext) -> (Option<usize>, bool) {
    view.read_with(cx, |view, _| (view.filter_menu_column(), view.filter_menu_in_panel()))
}

/// Presses and lets go of a key, as a button's keyboard press needs.
fn key_press(cx: &mut VisualTestContext, key: &'static str) {
    keys(cx, key);
    cx.simulate_event(ui::KeyUpEvent { keystroke: ui::Keystroke::parse(key).unwrap() });
    settle(cx);
}

fn rows(view: &Entity<GridView>, cx: &mut VisualTestContext) -> usize {
    view.update(cx, |view, cx| view.state().update(cx, |state, _| state.row_count()))
}

#[ui::test]
fn a_columns_menu_opens_inside_the_panel(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    keys(cx, "secondary-alt-f");
    press(cx, "filter-panel-edit-1");
    assert_eq!(in_panel(&view, cx), (Some(1), true));
    // Drawn in the panel in place of the list, with the menu's controls.
    let panel = cx.debug_bounds("filter-panel").expect("panel");
    let menu = cx.debug_bounds("filter-menu").expect("menu");
    assert!(panel.contains(&menu.origin) && panel.contains(&menu.bottom_right()), "{menu:?}");
    assert!(cx.debug_bounds("filter-panel-row-0").is_none());
    assert!(cx.debug_bounds("filter-panel-back").is_some());

    // The same checklist as under the title: one value left out.
    press(cx, "filter-value-0");
    press(cx, "filter-apply");
    assert_eq!(in_panel(&view, cx), (None, false));
    assert_eq!(rows(&view, cx), 8);
    assert_eq!(listed(&view, cx)[0], "Team, filtered");

    // Back to the list without a change.
    press(cx, "filter-panel-edit-0");
    assert_eq!(in_panel(&view, cx), (Some(1), true));
    press(cx, "filter-panel-back");
    assert_eq!(in_panel(&view, cx), (None, false));
    assert!(cx.debug_bounds("filter-panel-row-0").is_some());

    // Opened from the title, the menu hangs under it as before.
    press(cx, "filter-panel-edit-0");
    view.update_in(cx, |view, window, cx| view.open_filter_menu(1, window, cx));
    settle(cx);
    assert_eq!(in_panel(&view, cx), (Some(1), false));
    assert!(cx.debug_bounds("filter-panel-row-0").is_some());
    keys(cx, "escape");

    // Closing the panel closes a menu open in it.
    press(cx, "filter-panel-edit-0");
    keys(cx, "secondary-alt-f");
    assert_eq!(view.read_with(cx, |view, _| view.panel_tab()), None);
    assert_eq!(in_panel(&view, cx), (None, false));
}

#[ui::test]
fn the_menu_in_the_panel_is_reached_by_keys(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            assert!(state.set_column_filter(
                &ColumnId::new("n"),
                Some(Condition::Greater(Value::Int(9))),
                cx
            ))
        })
    });
    // The search field has the keyboard; the window's next focus (Tab
    // in a host's window) passes Clear all and Undo (Redo is disabled)
    // to the first column's button, N's, filtered, and Enter opens its
    // menu in the panel.
    keys(cx, "secondary-alt-f");
    for _ in 0..3 {
        cx.update(|window, cx| window.focus_next(cx));
        settle(cx);
    }
    key_press(cx, "enter");
    assert_eq!(in_panel(&view, cx), (Some(2), true));
    // Its field has the keyboard, holding the condition's value.
    keys(cx, "backspace 1 1 enter");
    settle(cx);
    assert_eq!(in_panel(&view, cx), (None, false));
    let condition = view.read_with(cx, |view, cx| {
        view.state().read(cx).column_filter(&ColumnId::new("n")).cloned()
    });
    assert_eq!(condition, Some(Condition::Greater(Value::Int(11))));
    // The keyboard is back on the column's button: Enter opens it again,
    // Escape closes the menu, and Escape again the panel.
    key_press(cx, "enter");
    assert_eq!(in_panel(&view, cx), (Some(2), true));
    keys(cx, "escape");
    assert_eq!(in_panel(&view, cx), (None, false));
    assert!(view.read_with(cx, |view, _| view.panel_tab()).is_some());
    keys(cx, "escape");
    assert_eq!(view.read_with(cx, |view, _| view.panel_tab()), None);
}
