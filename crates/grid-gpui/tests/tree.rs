// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rows shown as a tree, in a headless window: indented under their
//! parents, with an arrow that opens and closes, by key or pointer.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{keys, open_table, settle};
use grid_core::*;
use grid_gpui::{GridEvent, GridState, GridView};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

/// a (b (c)), d: names, each with its parent's ID.
fn family() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("parent", "Parent", ColumnType::Ref),
    ]);
    let a = table.push(&[Value::text("a"), Value::Null]).unwrap();
    let b = table.push(&[Value::text("b"), Value::Ref(a.0)]).unwrap();
    table.push(&[Value::text("c"), Value::Ref(b.0)]).unwrap();
    table.push(&[Value::text("d"), Value::Null]).unwrap();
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

fn firsts(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<String> {
    with(view, cx, |state, _| (0..state.row_count()).map(|row| state.cell_text(row, 0)).collect())
}

fn as_tree(cx: &mut TestAppContext) -> (Entity<GridView>, &mut VisualTestContext) {
    let (view, cx) = open_table(cx, family());
    with(&view, cx, |state, cx| state.set_tree(Some(ColumnId::new("parent")), cx));
    (view, cx)
}

#[ui::test]
fn rows_are_indented_under_their_parents_with_arrows(cx: &mut TestAppContext) {
    let (view, cx) = as_tree(cx);
    assert_eq!(firsts(&view, cx), ["▾ a", "  ▾ b", "       c", "   d"]);
    // The text a copy or an editor starts from is the cell's own.
    assert_eq!(with(&view, cx, |state, _| state.plain_text(1, 0)), "b");
    assert!(with(&view, cx, |state, _| state.tree_node(0)).is_some_and(|node| node.children == 1));
}

#[ui::test]
fn keys_close_and_open_the_active_row(cx: &mut TestAppContext) {
    let (view, cx) = as_tree(cx);
    keys(cx, "alt-left");
    assert_eq!(firsts(&view, cx), ["▸ a", "   d"]);
    keys(cx, "alt-right");
    assert_eq!(firsts(&view, cx).len(), 4);
}

#[ui::test]
fn a_press_on_the_arrow_closes_the_row_and_one_on_its_text_selects(cx: &mut TestAppContext) {
    let (view, cx) = as_tree(cx);
    let cell = view.read_with(cx, |view, _| view.cell_bounds(1, 0)).unwrap();
    let arrow = cell.origin + ui::point(ui::px(4.), cell.size.height / 2.);
    cx.simulate_click(arrow, Modifiers::none());
    settle(cx);
    assert_eq!(firsts(&view, cx), ["▾ a", "  ▸ b", "   d"]);
    let text = cell.origin + ui::point(cell.size.width - ui::px(4.), cell.size.height / 2.);
    cx.simulate_click(text, Modifiers::none());
    settle(cx);
    assert_eq!(firsts(&view, cx).len(), 3);
    let active = with(&view, cx, |state, _| state.selection().active.row);
    assert_eq!(active, 1);
}

#[ui::test]
fn a_column_that_holds_no_references_is_refused(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, family());
    let refused = Rc::new(RefCell::new(Vec::new()));
    let seen = refused.clone();
    let state = view.read_with(cx, |view, _| view.state().clone());
    cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &GridEvent, _| {
            if let GridEvent::Refused(why) = event {
                seen.borrow_mut().push(why.clone());
            }
        })
        .detach()
    });
    with(&view, cx, |state, cx| state.set_tree(Some(ColumnId::new("name")), cx));
    assert_eq!(refused.borrow().len(), 1);
    assert!(with(&view, cx, |state, _| state.query().tree.is_none()));
    assert_eq!(firsts(&view, cx), ["a", "b", "c", "d"]);
}

#[ui::test]
fn rows_are_not_moved_in_a_tree(cx: &mut TestAppContext) {
    let (view, cx) = as_tree(cx);
    let refusal = with(&view, cx, |state, _| state.row_move_refusal());
    assert_eq!(
        refusal,
        Some("rows can be moved only while the view is not sorted, grouped or a tree")
    );
    keys(cx, "down secondary-alt-down");
    assert_eq!(firsts(&view, cx), ["▾ a", "  ▾ b", "       c", "   d"]);
}

#[ui::test]
fn a_tree_row_tells_assistive_technology_its_text_and_whether_it_is_open(cx: &mut TestAppContext) {
    let (view, cx) = as_tree(cx);
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    settle(cx);
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let first = nodes.iter().find(|node| node.row == Some(0) && node.column == 0).unwrap();
    assert_eq!((first.value.as_str(), first.expanded), ("a", Some(true)));
    let leaf = nodes.iter().find(|node| node.row == Some(2) && node.column == 0).unwrap();
    assert_eq!((leaf.value.as_str(), leaf.expanded), ("c", None));
}

#[ui::test]
fn a_saved_tree_on_a_column_gone_is_dropped_alone(cx: &mut TestAppContext) {
    let (view, cx) = as_tree(cx);
    let mut saved = with(&view, cx, |state, _| state.view_state());
    saved.query.tree = Some(TreeSpec { parent: ColumnId::new("gone") });
    saved.query.sort =
        vec![SortKey { column: ColumnId::new("name"), direction: Direction::Descending }];
    let skipped = with(&view, cx, |state, cx| state.set_view_state(&saved, cx));
    assert!(!skipped.is_empty());
    let query = with(&view, cx, |state, _| state.query().clone());
    assert!(query.tree.is_none());
    assert_eq!(query.sort.len(), 1, "the rest of the query stays");
}
