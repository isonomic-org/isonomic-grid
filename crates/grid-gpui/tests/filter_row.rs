// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The filter row under the titles, in a headless window.

extern crate ui as gpui;

mod common;

use common::{click, keys, next_frames, open, open_table, settle};
use grid_core::{ColumnId, ColumnSpec, ColumnType, Condition, Table, Value};
use grid_gpui::{GridView, MOST_FILTER_CHARS};
use ui::{Entity, Focusable as _, Modifiers, TestAppContext, VisualTestContext};

fn press(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is not drawn"));
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
    cx.simulate_click(bounds.center(), Modifiers::default());
    settle(cx);
}

fn condition(view: &Entity<GridView>, cx: &mut VisualTestContext, id: &str) -> Option<Condition> {
    view.read_with(cx, |view, cx| view.state().read(cx).column_filter(&ColumnId::new(id)).cloned())
}

fn rows(view: &Entity<GridView>, cx: &mut VisualTestContext) -> usize {
    view.update(cx, |view, cx| view.state().update(cx, |state, _| state.row_count()))
}

fn grid_focused(view: &Entity<GridView>, cx: &mut VisualTestContext) -> bool {
    cx.update(|window, cx| view.read(cx).focus_handle(cx).is_focused(window))
}

#[ui::test]
fn typing_in_the_row_sets_the_columns_condition(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    let top = view.read_with(cx, |view, _| view.cell_bounds(0, 0)).unwrap().top();
    keys(cx, "secondary-alt-r");
    next_frames(cx);
    settle(cx);
    let below = view.read_with(cx, |view, _| view.cell_bounds(0, 0)).unwrap();
    assert!(below.top() > top, "the cells start under the filter row");
    assert_eq!(view.read_with(cx, |view, _| view.filter_row_controls()), 3);
    // The titles stay above the row: a press on one still sorts.
    let title = view.read_with(cx, |view, _| view.header_point(2)).unwrap();
    let row = cx.debug_bounds("filter-row-2").unwrap();
    assert!(title.y < row.top());

    press(cx, "filter-row-1");
    cx.simulate_input("INF");
    settle(cx);
    assert_eq!(condition(&view, cx, "team"), Some(Condition::Contains("INF".into())));
    assert_eq!(rows(&view, cx), 4);
    keys(cx, "backspace backspace backspace");
    assert_eq!(condition(&view, cx, "team"), None, "clearing the field removes it");
    assert_eq!(rows(&view, cx), 12);

    // A number column's field equals; text that does not read leaves
    // the condition as it was.
    press(cx, "filter-row-2");
    cx.simulate_input("5");
    settle(cx);
    assert_eq!(condition(&view, cx, "n"), Some(Condition::Equals(Value::Int(5))));
    cx.simulate_input("x");
    settle(cx);
    assert_eq!(condition(&view, cx, "n"), Some(Condition::Equals(Value::Int(5))));

    // Cleared elsewhere, the field empties.
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.clear_filters(cx)));
    settle(cx);
    settle(cx);
    let text = view.read_with(cx, |view, cx| view.filter_row_text(2, cx));
    assert_eq!(text.as_deref(), Some(""));
}

#[ui::test]
fn keys_move_between_the_cells_and_the_row(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    click(&view, cx, 0, 1, Modifiers::default());
    keys(cx, "alt-f");
    assert!(!grid_focused(&view, cx));
    cx.simulate_input("core");
    settle(cx);
    assert_eq!(condition(&view, cx, "team"), Some(Condition::Contains("core".into())));
    // Tab goes on to N's field, and on from the last back to the cells.
    keys(cx, "tab");
    assert!(!grid_focused(&view, cx));
    keys(cx, "tab");
    assert!(grid_focused(&view, cx));
    // Escape from a field goes back too.
    keys(cx, "alt-f escape");
    assert!(grid_focused(&view, cx));
    // The row hides with its key; the filter stays.
    keys(cx, "secondary-alt-r");
    next_frames(cx);
    assert!(cx.debug_bounds("filter-row").is_none());
    assert_eq!(rows(&view, cx), 2);
}

#[ui::test]
fn a_yes_or_no_column_switches_through_any_yes_and_no(cx: &mut TestAppContext) {
    let mut table = Table::new(vec![ColumnSpec::new("done", "Done", ColumnType::Bool)]);
    for done in [true, false, true] {
        table.push(&[Value::Bool(done)]).unwrap();
    }
    let (view, cx) = open_table(cx, table);
    // Wide enough for the switch, whatever the fonts.
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.set_width(0, 12.0, cx)));
    keys(cx, "secondary-alt-r");
    next_frames(cx);
    press(cx, "filter-row-0");
    assert_eq!(condition(&view, cx, "done"), Some(Condition::Equals(Value::Bool(true))));
    assert_eq!(rows(&view, cx), 2);
    press(cx, "filter-row-0");
    assert_eq!(rows(&view, cx), 1);
    press(cx, "filter-row-0");
    assert_eq!(condition(&view, cx, "done"), None);
}

#[ui::test]
fn a_long_paste_is_cut(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    keys(cx, "secondary-alt-r");
    next_frames(cx);
    press(cx, "filter-row-0");
    cx.simulate_input(&"a".repeat(MOST_FILTER_CHARS * 3));
    settle(cx);
    let text = view.read_with(cx, |view, cx| view.filter_row_text(0, cx)).unwrap();
    assert_eq!(text.chars().count(), MOST_FILTER_CHARS);
}

#[ui::test]
fn only_columns_in_view_have_controls(cx: &mut TestAppContext) {
    let mut specs: Vec<ColumnSpec> = (0..1999)
        .map(|index| ColumnSpec::new(&format!("c{index}"), &format!("C{index}"), ColumnType::Int))
        .collect();
    specs.push(ColumnSpec::new("blob", "Blob", ColumnType::Bytes));
    let mut table = Table::new(specs);
    let mut row = vec![Value::Int(1); 1999];
    row.push(Value::Null);
    table.push(&row).unwrap();
    let (view, cx) = open_table(cx, table);
    keys(cx, "secondary-alt-r");
    next_frames(cx);
    let drawn = view.read_with(cx, |view, _| view.filter_row_controls());
    assert!(drawn > 0 && drawn < 100, "{drawn} controls");
    // A hidden column has no control; its filter still applies.
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.set_column_filter(
                &ColumnId::new("c0"),
                Some(Condition::Equals(Value::Int(2))),
                cx,
            );
            state.hide_column(0, cx);
        })
    });
    settle(cx);
    assert_eq!(rows(&view, cx), 0);
    assert!(cx.debug_bounds("filter-row-0").is_some(), "the next column's control");
}
