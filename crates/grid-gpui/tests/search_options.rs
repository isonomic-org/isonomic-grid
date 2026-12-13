// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The search bar's options, whole words, exact case and regular
//! expressions, in a headless window.

extern crate ui as gpui;

mod common;

use common::{keys, open_table, settle};
use grid_core::{ColumnSpec, ColumnType, SearchOptions, Table, Value};
use grid_gpui::{GridState, GridView};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

fn cities() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("city", "City", ColumnType::Text),
        ColumnSpec::new("note", "Note", ColumnType::Text),
    ]);
    for (city, note) in
        [("Zürich", "near Basel"), ("zurich", "category"), ("Basel", "a cat"), ("Bern", "")]
    {
        table.push(&[Value::text(city), Value::text(note)]).unwrap();
    }
    table
}

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    view.update(cx, |view, cx| view.state().update(cx, f))
}

fn rows(view: &Entity<GridView>, cx: &mut VisualTestContext) -> usize {
    settle(cx);
    with(view, cx, |state, _| state.row_count())
}

fn press(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("no {selector}"));
    cx.simulate_click(bounds.center(), Modifiers::default());
    settle(cx);
}

#[ui::test]
fn words_may_sit_in_different_columns(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, cities());
    with(&view, cx, |state, cx| state.set_search("basel zur", cx));
    assert_eq!(rows(&view, cx), 0, "the text whole, as in 1.0");
    let words = SearchOptions::default().words(true);
    with(&view, cx, |state, cx| state.set_search_options(words, cx));
    assert_eq!(rows(&view, cx), 1);
}

#[ui::test]
fn the_toggles_narrow_the_search_and_save_with_the_query(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, cities());
    keys(cx, "secondary-f");
    cx.simulate_input("zurich");
    assert_eq!(rows(&view, cx), 2);
    assert!(cx.debug_bounds("search-options").is_some());

    // Match case: only the lower-case "zurich".
    press(cx, "search-exact-case");
    assert!(with(&view, cx, |state, _| state.search_options().is_exact_case()));
    assert_eq!(rows(&view, cx), 1);
    press(cx, "search-exact-case");
    assert_eq!(rows(&view, cx), 2);

    // Words: each word in some column, in any order.
    with(&view, cx, |state, cx| state.set_search("basel zur", cx));
    assert_eq!(rows(&view, cx), 0);
    press(cx, "search-words");
    assert_eq!(rows(&view, cx), 1);
    press(cx, "search-words");

    // Whole words: "cat" no longer matches "category".
    with(&view, cx, |state, cx| state.set_search("cat", cx));
    assert_eq!(rows(&view, cx), 2);
    press(cx, "search-whole-words");
    assert_eq!(rows(&view, cx), 1);
    let saved = with(&view, cx, |state, _| state.query().clone());
    assert!(saved.search_options.is_whole_words());
}

#[ui::test]
fn an_invalid_expression_keeps_no_rows_and_says_why(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, cities());
    keys(cx, "secondary-f");
    press(cx, "search-regex");
    cx.simulate_input("(");
    assert_eq!(rows(&view, cx), 0);
    let error = with(&view, cx, |state, _| state.search_error()).unwrap();
    assert!(error.starts_with("Invalid regular expression"), "{error}");
    assert!(cx.debug_bounds("search-error").is_some());
    // Fixed, it matches; the message goes.
    with(&view, cx, |state, cx| state.set_search("^b", cx));
    assert_eq!(rows(&view, cx), 2);
    assert!(cx.debug_bounds("search-error").is_none());
    // An expression matching empty text keeps every row.
    with(&view, cx, |state, cx| state.set_search("x*", cx));
    assert_eq!(rows(&view, cx), 4);
}

#[ui::test]
fn setting_the_same_options_runs_nothing_again(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, cities());
    with(&view, cx, |state, cx| state.set_search("zurich", cx));
    let options = SearchOptions::default().exact_case(true);
    with(&view, cx, |state, cx| state.set_search_options(options, cx));
    assert_eq!(rows(&view, cx), 1);
    with(&view, cx, |state, cx| state.set_search_options(options, cx));
    assert_eq!(with(&view, cx, |state, _| state.search_options()), options);
}
