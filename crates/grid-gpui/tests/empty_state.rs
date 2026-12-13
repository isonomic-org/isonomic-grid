// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The body with no rows to show: a message that there are none or
//! that none matches, a button to clear the filter and search or to
//! add a row, and a header that still works.

extern crate ui as gpui;

mod common;

use common::{keys, open, open_table, settle};
use grid_core::{ColumnId, ColumnSpec, ColumnType, Table, ViewQuery};
use grid_gpui::{Empty, GridView};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

fn empty(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Option<Empty> {
    view.update(cx, |view, cx| view.state().update(cx, |state, _| state.empty()))
}

fn message(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Option<String> {
    view.update(cx, |view, cx| view.empty_message(cx)).map(|text| text.to_string())
}

fn rows(view: &Entity<GridView>, cx: &mut VisualTestContext) -> usize {
    view.update(cx, |view, cx| view.state().update(cx, |state, _| state.row_count()))
}

#[ui::test]
fn a_table_with_no_rows_says_so_under_a_working_header(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 0);
    settle(cx);
    assert_eq!(empty(&view, cx), Some(Empty::NoRows));
    assert_eq!(message(&view, cx).as_deref(), Some("No rows"));
    let body = cx.debug_bounds("grid-empty").expect("the message is drawn");
    let title = view.read_with(cx, |view, _| view.header_point(0)).expect("the header is drawn");
    assert!(body.top() > title.y, "the message sits under the header");
    assert!(cx.debug_bounds("grid-clear-filters").is_none());
    assert!(cx.debug_bounds("grid-add-row").is_none(), "only when the host allows it");
    // The header still sorts.
    cx.simulate_click(title, Modifiers::none());
    settle(cx);
    let sorted = view.read_with(cx, |view, cx| view.state().read(cx).query().sort.len());
    assert_eq!(sorted, 1);
    // Every key on it is harmless.
    keys(cx, "down up enter escape space tab secondary-a secondary-c delete f2 escape");
    assert_eq!(empty(&view, cx), Some(Empty::NoRows));
}

#[ui::test]
fn a_search_with_no_matches_offers_to_clear_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 5);
    assert_eq!(empty(&view, cx), None);
    assert!(cx.debug_bounds("grid-empty").is_none());
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.set_search("nothing here", cx)));
    settle(cx);
    assert_eq!(empty(&view, cx), Some(Empty::NoMatches));
    assert_eq!(message(&view, cx).as_deref(), Some("No rows match the filter"));
    let clear = cx.debug_bounds("grid-clear-filters").expect("a clear button");
    cx.simulate_click(clear.center(), Modifiers::none());
    settle(cx);
    assert_eq!(rows(&view, cx), 5);
    assert_eq!(empty(&view, cx), None);
    assert!(cx.debug_bounds("grid-empty").is_none());
}

#[ui::test]
fn the_host_replaces_the_text_and_allows_adding_a_row(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 0);
    view.update(cx, |view, cx| view.set_empty_text("Nothing yet", "Nothing found", true, cx));
    settle(cx);
    assert_eq!(message(&view, cx).as_deref(), Some("Nothing yet"));
    let add = cx.debug_bounds("grid-add-row").expect("an add button");
    cx.simulate_click(add.center(), Modifiers::none());
    settle(cx);
    assert_eq!(rows(&view, cx), 1);
    assert_eq!(empty(&view, cx), None);
}

#[ui::test]
fn a_read_only_table_offers_no_row_to_add(cx: &mut TestAppContext) {
    let specs = vec![ColumnSpec::new("name", "Name", ColumnType::Text).read_only(true)];
    let (view, cx) = open_table(cx, Table::new(specs));
    view.update(cx, |view, cx| view.set_empty_text("None", "None match", true, cx));
    settle(cx);
    let read_only = view.read_with(cx, |view, cx| view.state().read(cx).is_read_only());
    assert!(read_only);
    assert!(cx.debug_bounds("grid-add-row").is_none());
    assert!(cx.debug_bounds("grid-empty").is_some());
}

#[ui::test]
fn a_grid_with_no_columns_shows_the_message(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, Table::new(Vec::new()));
    assert_eq!(empty(&view, cx), Some(Empty::NoRows));
    assert!(cx.debug_bounds("grid-empty").is_some());
    keys(cx, "down right enter escape");
}

#[ui::test]
fn closed_groups_are_not_empty(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let query = ViewQuery { group_by: vec![ColumnId::new("team")], ..Default::default() };
            state.set_query(query, cx)
        })
    });
    settle(cx);
    assert!(rows(&view, cx) > 0);
    assert_eq!(empty(&view, cx), None);
}
