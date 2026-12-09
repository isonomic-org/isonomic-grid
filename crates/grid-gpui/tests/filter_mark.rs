// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A filtered column's title carries a mark, from a column's menu or the
//! filter builder, and assistive technology hears it.

extern crate ui as gpui;

mod common;

use common::{open, settle};
use grid_core::*;
use grid_gpui::{AccessibleRole, GridState, GridView};
use ui::{Entity, TestAppContext, VisualTestContext};

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    settle(cx);
    out
}

fn titles(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<String> {
    with(view, cx, |state, _| (0..3).map(|column| state.header_text(column)).collect())
}

#[ui::test]
fn a_filtered_columns_title_has_a_mark(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 20);
    assert_eq!(titles(&view, cx), ["Name", "Team", "N"]);
    let at_most = Condition::AtMost(Value::Int(6));
    with(&view, cx, |state, cx| state.set_column_filter(&ColumnId::new("n"), Some(at_most), cx));
    with(&view, cx, |state, cx| state.sort(2, Some(Direction::Ascending), cx));
    assert_eq!(titles(&view, cx), ["Name", "Team", "N ↑ •"]);
    assert!(with(&view, cx, |state, _| state.is_filtered(2)));
    // A filter from the builder marks the columns it tests too.
    let team = Filter::Is {
        column: ColumnId::new("team"),
        compare: Compare::Eq,
        value: Value::text("core"),
    };
    with(&view, cx, |state, cx| state.set_filter_tree(Some(FilterTree::Filter(team)), cx));
    assert_eq!(titles(&view, cx), ["Name", "Team •", "N ↑ •"]);
    // Assistive technology hears which titles are filtered.
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    settle(cx);
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let heard: Vec<(String, String)> = (nodes.iter())
        .filter(|node| node.role == AccessibleRole::ColumnHeader)
        .map(|node| (node.label.clone(), node.value.clone()))
        .collect();
    let expect = |label: &str, value: &str| (label.to_owned(), value.to_owned());
    assert_eq!(heard, [expect("Name", ""), expect("Team", "Filtered"), expect("N", "Filtered")]);
    // Cleared, the marks go.
    with(&view, cx, |state, cx| state.set_filter_tree(None, cx));
    with(&view, cx, |state, cx| state.set_column_filter(&ColumnId::new("n"), None, cx));
    assert_eq!(titles(&view, cx), ["Name", "Team", "N ↑"]);
}
