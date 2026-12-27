// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A column's filter menu offers the filters an app registered for the
//! column's type, under their labels, with a field per parameter.

extern crate ui as gpui;

mod common;

use common::{click, keys, open_table, settle};
use grid_core::*;
use grid_gpui::{BuildFilter, ClearColumnFilter, GridState, GridView};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

fn multiple(value: &Value, params: &[Value]) -> bool {
    matches!((value, params), (Value::Int(n), [Value::Int(of)]) if *of != 0 && n % of == 0)
}

fn within(value: &Value, params: &[Value]) -> bool {
    matches!((value, params), (Value::Int(n), [Value::Int(low), Value::Int(high)])
        if low <= n && n <= high)
}

fn never(_: &Value, _: &[Value]) -> bool {
    false
}

fn table() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    for n in 1..=12 {
        table.push(&[Value::text(&format!("row {n}")), Value::Int(n)]).ok();
    }
    let int = ParamType::Is(ColumnType::Int);
    let entry = FilterEntry::new("Multiple of", &[ColumnType::Int], &[int], multiple);
    assert!(table.register_filter("app.multiple", entry).is_ok());
    let entry = FilterEntry::new("Within", &[ColumnType::Int], &[int, int], within);
    assert!(table.register_filter("app.within", entry).is_ok());
    let entry = FilterEntry::new("Three", &[ColumnType::Int], &[ParamType::Column; 3], never);
    assert!(table.register_filter("app.three", entry).is_ok());
    let entry = FilterEntry::new("Text only", &[ColumnType::Text], &[], never);
    assert!(table.register_filter("app.text", entry).is_ok());
    table
}

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    view.update(cx, |view, cx| view.state().update(cx, f))
}

fn press(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is not drawn"));
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
    cx.simulate_click(bounds.center(), Modifiers::default());
    settle(cx);
}

fn rows(view: &Entity<GridView>, cx: &mut VisualTestContext) -> usize {
    with(view, cx, |state, _| state.row_count())
}

fn named(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Option<Filter> {
    with(view, cx, |state, _| state.column_named_filter(&ColumnId::new("n")).cloned())
}

/// Types `text` in place of what a field holds.
fn type_in(cx: &mut VisualTestContext, selector: &'static str, text: &str) {
    press(cx, selector);
    keys(cx, "secondary-a backspace");
    cx.simulate_input(text);
    settle(cx);
}

#[ui::test]
fn a_registered_filter_is_chosen_in_the_menu_and_read_back(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    click(&view, cx, 0, 1, Modifiers::default());
    keys(cx, "alt-down");
    // Offered for numbers: multiple of and within, not the text one nor
    // the one of more parameters than the menu has fields.
    assert!(cx.debug_bounds("filter-named-0").is_some());
    assert!(cx.debug_bounds("filter-named-1").is_some());
    assert!(cx.debug_bounds("filter-named-2").is_none());
    press(cx, "filter-named-0");
    assert!(cx.debug_bounds("filter-second").is_none(), "one parameter, one field");
    type_in(cx, "filter-first", "4");
    press(cx, "filter-apply");
    assert_eq!(named(&view, cx), Some(Filter::named("n", "app.multiple", vec![Value::Int(4)])));
    assert_eq!(rows(&view, cx), 3);
    assert!(with(&view, cx, |state, _| state.is_filtered(1)));
    assert_eq!(with(&view, cx, |state, _| state.column_filter(&ColumnId::new("n")).cloned()), None);

    // Reopened, the menu reads it back; applied again, it is the same.
    keys(cx, "alt-down");
    let chosen = view.read_with(cx, |view, _| view.filter_menu_named());
    assert_eq!(chosen.as_deref(), Some("app.multiple"));
    press(cx, "filter-apply");
    assert_eq!(rows(&view, cx), 3);

    // Two parameters; it replaces the first, not joins it.
    keys(cx, "alt-down");
    press(cx, "filter-named-1");
    type_in(cx, "filter-first", "2");
    type_in(cx, "filter-second", "5");
    press(cx, "filter-apply");
    let want = Filter::named("n", "app.within", vec![Value::Int(2), Value::Int(5)]);
    assert_eq!(named(&view, cx), Some(want));
    assert_eq!(rows(&view, cx), 4);

    // The builder shows it as its rule.
    cx.dispatch_action(BuildFilter);
    settle(cx);
    assert!(cx.debug_bounds("builder-second-0").is_some());
    keys(cx, "escape");
    settle(cx);

    // A kind takes its place; clearing the column clears either.
    keys(cx, "alt-down");
    press(cx, "filter-kind-0");
    type_in(cx, "filter-first", "7");
    press(cx, "filter-apply");
    assert_eq!(named(&view, cx), None);
    assert_eq!(rows(&view, cx), 1);
    keys(cx, "alt-down");
    press(cx, "filter-named-0");
    type_in(cx, "filter-first", "6");
    press(cx, "filter-apply");
    assert_eq!(rows(&view, cx), 2);
    cx.dispatch_action(ClearColumnFilter);
    settle(cx);
    assert_eq!(named(&view, cx), None);
    assert_eq!(rows(&view, cx), 12);
}

#[ui::test]
fn a_parameter_that_does_not_read_keeps_the_menu_open(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    click(&view, cx, 0, 1, Modifiers::default());
    keys(cx, "alt-down");
    press(cx, "filter-named-0");
    type_in(cx, "filter-first", "four");
    press(cx, "filter-apply");
    assert_eq!(named(&view, cx), None);
    assert!(view.read_with(cx, |view, _| view.filter_menu_error()).is_some());
    assert_eq!(rows(&view, cx), 12);
}
