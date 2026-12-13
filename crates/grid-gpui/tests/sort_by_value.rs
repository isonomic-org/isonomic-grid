// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A column that sorts by another column's values, and one that sorts
//! with a registered comparator, in the view.

extern crate ui as gpui;

mod common;

use std::cmp::Ordering;

use common::{open_table, settle, text};
use grid_core::*;
use grid_gpui::{GridState, GridView};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

/// Status, sorted by the hidden Weight, and Word, sorted by length.
fn table() -> Table {
    let specs = vec![
        ColumnSpec::new("status", "Status", ColumnType::Text).sort_by("weight"),
        ColumnSpec::new("word", "Word", ColumnType::Text).comparator("length"),
        ColumnSpec::new("weight", "Weight", ColumnType::Int),
    ];
    let mut table = Table::new(specs);
    table.register_comparator("length", by_length);
    let rows = [("Done", "ccc", 3), ("Open", "a", 1), ("Blocked", "bbbb", 0), ("Review", "bb", 2)];
    for (status, word, weight) in rows {
        table.push(&[Value::text(status), Value::text(word), Value::Int(weight)]).unwrap();
    }
    table
}

fn by_length(a: &Value, b: &Value) -> Ordering {
    let length = |value: &Value| value.as_str().map_or(0, |text| text.chars().count());
    length(a).cmp(&length(b))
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

fn press_title(view: &Entity<GridView>, cx: &mut VisualTestContext, column: usize) {
    let at = view.read_with(cx, |view, _| view.header_point(column)).unwrap();
    cx.simulate_click(at, Modifiers::default());
    settle(cx);
}

fn column(view: &Entity<GridView>, cx: &mut VisualTestContext, column: usize) -> Vec<String> {
    (0..4).map(|row| text(view, cx, row, column)).collect()
}

#[ui::test]
fn a_status_column_sorts_by_its_hidden_weight_from_a_header_click(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    with(&view, cx, |state, cx| state.hide_column(2, cx));
    press_title(&view, cx, 0);
    assert_eq!(column(&view, cx, 0), ["Blocked", "Open", "Review", "Done"]);
    press_title(&view, cx, 0);
    assert_eq!(column(&view, cx, 0), ["Done", "Review", "Open", "Blocked"]);
}

#[ui::test]
fn a_column_sorts_with_its_comparator_from_a_header_click(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    press_title(&view, cx, 1);
    assert_eq!(column(&view, cx, 1), ["a", "bb", "ccc", "bbbb"]);
}

#[ui::test]
fn a_saved_sort_on_a_comparator_the_table_lacks_is_dropped(cx: &mut TestAppContext) {
    let mut lacking = Table::new(vec![
        ColumnSpec::new("word", "Word", ColumnType::Text).comparator("length"),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    lacking.push(&[Value::text("a"), Value::Int(1)]).unwrap();
    let (view, cx) = open_table(cx, lacking);
    let mut saved = with(&view, cx, |state, _| state.view_state());
    saved.query.sort =
        vec![SortKey::new("word", Direction::Ascending), SortKey::new("n", Direction::Descending)];
    let skipped = with(&view, cx, |state, cx| state.set_view_state(&saved, cx));
    assert!(skipped.contains(&Skipped::SortKey(ColumnId::new("word"))), "{skipped:?}");
    let sort = with(&view, cx, |state, _| state.query().sort.clone());
    assert_eq!(sort, [SortKey::new("n", Direction::Descending)]);
    // Its title does not sort either.
    assert!(!with(&view, cx, |state, _| state.can_sort(0)));
}
