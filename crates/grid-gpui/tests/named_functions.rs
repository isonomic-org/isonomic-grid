// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Filters and aggregations registered by name, in the view.

extern crate ui as gpui;

mod common;

use common::{open_table, settle, text};
use grid_core::*;
use grid_gpui::{GridState, GridView};
use ui::{Entity, TestAppContext, VisualTestContext};

fn odd(value: &Value, _: &[Value]) -> bool {
    matches!(value, Value::Int(n) if n % 2 != 0)
}

fn table() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    for (name, n) in [("a", 1), ("b", 2), ("c", 3), ("d", 4)] {
        table.push(&[Value::text(name), Value::Int(n)]).ok();
    }
    let entry = FilterEntry::new("Odd", &[ColumnType::Int], &[], odd);
    assert!(table.register_filter("app.odd", entry).is_ok());
    table
}

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    settle(cx);
    out
}

#[ui::test]
fn a_registered_filter_keeps_its_rows_in_the_view(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    let tree = FilterTree::Filter(Filter::named("n", "app.odd", Vec::new()));
    assert!(with(&view, cx, |state, cx| state.set_filter_tree(Some(tree), cx)));
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 2);
    assert_eq!([text(&view, cx, 0, 0), text(&view, cx, 1, 0)], ["a", "c"]);
}

#[ui::test]
fn a_saved_view_naming_a_hundred_unknown_functions_loads_without_them(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    let mut saved = with(&view, cx, |state, _| state.view_state());
    saved.query.sort = vec![SortKey::new("n", Direction::Descending)];
    saved.query.aggregates =
        (0..100).map(|n| Aggregate::named("n", &format!("app.missing{n}"))).collect();
    saved.query.aggregates.push(Aggregate::named("n", "sum"));
    saved.query.filter = Some(Filter::named("n", "app.gone", Vec::new()));
    let skipped = with(&view, cx, |state, cx| state.set_view_state(&saved, cx));
    let functions = skipped.iter().filter(|s| matches!(s, Skipped::Function(_))).count();
    assert_eq!(functions, 100, "{skipped:?}");
    assert!(skipped.contains(&Skipped::Function("app.missing7".into())));
    assert!(skipped.iter().any(|s| matches!(s, Skipped::FilterTree(_))), "{skipped:?}");
    let query = with(&view, cx, |state, _| state.query().clone());
    assert_eq!(query.sort, saved.query.sort);
    assert_eq!(query.aggregates, vec![Aggregate::named("n", "sum")]);
    assert_eq!(query.filter, None);
    assert_eq!(text(&view, cx, 0, 0), "d");
}
