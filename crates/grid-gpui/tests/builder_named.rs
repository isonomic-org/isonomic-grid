// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Filters an app registered by name, chosen in the filter builder.

extern crate ui as gpui;

mod common;

use common::{open_table, settle};
use grid_core::*;
use grid_gpui::{BuildFilter, GridState, GridView};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

fn multiple(value: &Value, params: &[Value]) -> bool {
    matches!((value, params), (Value::Int(n), [Value::Int(of)]) if *of != 0 && n % of == 0)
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
    let of = [ParamType::Is(ColumnType::Int)];
    let entry = FilterEntry::new("Multiple of", &[ColumnType::Int], &of, multiple);
    assert!(table.register_filter("app.multiple", entry).is_ok());
    let three = [ParamType::Column; 3];
    let entry = FilterEntry::new("Three", &[ColumnType::Int], &three, never);
    assert!(table.register_filter("app.three", entry).is_ok());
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

/// Opens the builder with one condition on N naming `name`, types
/// `typed` in its first field, and applies it.
fn apply(view: &Entity<GridView>, cx: &mut VisualTestContext, name: &str, typed: &str) {
    cx.dispatch_action(BuildFilter);
    settle(cx);
    view.update(cx, |view, cx| view.builder_remove(&[0], cx));
    settle(cx);
    press(cx, "builder-add-root");
    view.update(cx, |view, cx| {
        view.builder_set_column(&[0], &ColumnId::new("n"), cx);
        view.builder_set_named(&[0], name, cx);
    });
    settle(cx);
    if !typed.is_empty() {
        press(cx, "builder-first-0");
        cx.simulate_input(typed);
        settle(cx);
    }
    press(cx, "builder-apply");
}

fn tree(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Option<FilterTree> {
    with(view, cx, |state, _| state.filter_tree().cloned())
}

fn rows(view: &Entity<GridView>, cx: &mut VisualTestContext) -> usize {
    with(view, cx, |state, _| state.row_count())
}

#[ui::test]
fn a_registered_filter_is_chosen_typed_and_read_back(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    apply(&view, cx, "app.multiple", "3");
    assert_eq!(rows(&view, cx), 4);
    let named = Filter::named("n", "app.multiple", vec![Value::Int(3)]);
    let want = FilterTree::Group { any: false, parts: vec![FilterTree::Filter(named)] };
    assert_eq!(tree(&view, cx), Some(want.clone()));

    // Opened again, the rule reads back as it was and applies the same.
    cx.dispatch_action(BuildFilter);
    settle(cx);
    assert!(cx.debug_bounds("builder-first-0").is_some());
    assert!(cx.debug_bounds("builder-second-0").is_none());
    press(cx, "builder-apply");
    assert_eq!(tree(&view, cx), Some(want));
    assert_eq!(rows(&view, cx), 4);
}

#[ui::test]
fn a_parameter_that_does_not_read_is_refused(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    apply(&view, cx, "app.multiple", "");
    assert_eq!(tree(&view, cx), None);
    assert_eq!(rows(&view, cx), 12);
    press(cx, "builder-first-0");
    cx.simulate_input("three");
    settle(cx);
    press(cx, "builder-apply");
    assert_eq!(tree(&view, cx), None);
}

#[ui::test]
fn a_filter_of_more_parameters_than_fields_is_not_offered(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    apply(&view, cx, "app.three", "5");
    // The rule stayed the column's own first kind, not the app's filter.
    let tree = tree(&view, cx);
    let text = format!("{tree:?}");
    assert!(!text.contains("app.three"), "{text}");
}
