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
