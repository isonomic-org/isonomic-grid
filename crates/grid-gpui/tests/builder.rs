// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The filter builder in a headless window.

extern crate ui as gpui;

mod common;

use common::{click, keys, open, settle};
use grid_core::limits::MAX_FILTER_DEPTH;
use grid_core::{
    ColumnFilter, ColumnId, Compare, Condition, ConditionKind, Filter, FilterTree, Value,
};
use grid_gpui::{BUILDER_DEPTH, BuildFilter, GridState, GridView};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    view.update(cx, |view, cx| view.state().update(cx, f))
}

fn press(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is not drawn"));
    // The pointer comes to rest on it first, as a person's would.
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
    cx.simulate_click(bounds.center(), Modifiers::default());
    settle(cx);
}

fn rows(view: &Entity<GridView>, cx: &mut VisualTestContext) -> usize {
    with(view, cx, |state, _| state.row_count())
}

fn tree(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Option<FilterTree> {
    with(view, cx, |state, _| state.filter_tree().cloned())
}

fn build(cx: &mut VisualTestContext) {
    cx.dispatch_action(BuildFilter);
    settle(cx);
}

fn rule(column: &str, condition: Condition) -> FilterTree {
    FilterTree::Rule(ColumnFilter::new(column, condition))
}

#[ui::test]
fn the_builder_sets_nested_groups(cx: &mut TestAppContext) {
    // Twelve rows named "row 000000" on; n from 12 down to 1.
    let (view, cx) = open(cx, 12);
    build(cx);
    assert!(view.read_with(cx, |view, _| view.builder_open()));
    // A new condition is on the active cell's column, text "contains".
    press(cx, "builder-add-root");
    press(cx, "builder-first-0");
    cx.simulate_input("00001");
    settle(cx);
    press(cx, "builder-apply");
    assert!(!view.read_with(cx, |view, _| view.builder_open()));
    assert_eq!(rows(&view, cx), 3, "rows 1, 10 and 11");
    let contains = rule("name", Condition::Contains("00001".into()));
    assert_eq!(
        tree(&view, cx),
        Some(FilterTree::Group { any: false, parts: vec![contains.clone()] })
    );

    // Opened again it holds that tree; "any" with a group of its own.
    build(cx);
    press(cx, "builder-join-root");
    press(cx, "builder-group-root");
    press(cx, "builder-add-1");
    view.update(cx, |view, cx| {
        view.builder_set_column(&[1, 0], &ColumnId::new("n"), cx);
        view.builder_set_kind(&[1, 0], ConditionKind::Greater, cx);
    });
    settle(cx);
    // A blank value is refused, and the builder stays open.
    keys(cx, "enter");
    press(cx, "builder-apply");
    let error = view.read_with(cx, |view, _| view.builder_error());
    assert!(error.as_deref().is_some_and(|e| e.starts_with("N:")), "{error:?}");
    press(cx, "builder-first-1-0");
    cx.simulate_input("10");
    settle(cx);
    keys(cx, "enter");
    assert!(!view.read_with(cx, |view, _| view.builder_open()));
    // Rows 1, 10 and 11 by name, or 0 and 1 by n.
    assert_eq!(rows(&view, cx), 4);
    let greater = rule("n", Condition::Greater(Value::Int(10)));
    assert_eq!(
        tree(&view, cx),
        Some(FilterTree::Group {
            any: true,
            parts: vec![contains, FilterTree::Group { any: false, parts: vec![greater] }]
        })
    );
    let status = view.update(cx, |view, cx| view.status_text(cx));
    assert_eq!(status.filter.as_deref(), Some("Filtered by Name, N"));

    // Escape drops a draft; an emptied draft clears the tree.
    build(cx);
    press(cx, "builder-remove-0");
    keys(cx, "escape");
    assert!(!view.read_with(cx, |view, _| view.builder_open()));
    assert_eq!(rows(&view, cx), 4);
    build(cx);
    press(cx, "builder-remove-1");
    press(cx, "builder-remove-0");
    press(cx, "builder-apply");
    assert_eq!(tree(&view, cx), None);
    assert_eq!(rows(&view, cx), 12);
}

#[ui::test]
fn the_builder_keeps_what_it_cannot_edit(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    // A filter a host set whole is kept as it is beside new parts.
    let given =
        Filter::Is { column: ColumnId::new("n"), compare: Compare::Le, value: Value::Int(6) };
    with(&view, cx, |state, cx| state.set_built_filter(Some(given.clone()), cx));
    // A checklist set in the menu stays one in the builder.
    let set = Condition::InSet(vec![Value::text("core")]);
    with(&view, cx, |state, cx| {
        let tree = FilterTree::Group { any: false, parts: vec![rule("team", set.clone())] };
        state.set_filter_tree(Some(tree), cx)
    });
    assert_eq!(rows(&view, cx), 4);
    build(cx);
    press(cx, "builder-apply");
    assert_eq!(
        tree(&view, cx),
        Some(FilterTree::Group { any: false, parts: vec![rule("team", set)] })
    );

    with(&view, cx, |state, cx| state.set_built_filter(Some(given.clone()), cx));
    // A new condition starts on the active cell's column.
    click(&view, cx, 0, 2, Modifiers::default());
    build(cx);
    press(cx, "builder-add-root");
    press(cx, "builder-first-1");
    cx.simulate_input("3");
    settle(cx);
    press(cx, "builder-apply");
    // n at most 6, and n equal to 3.
    assert_eq!(rows(&view, cx), 1);
    assert_eq!(
        tree(&view, cx),
        Some(FilterTree::Group {
            any: false,
            parts: vec![FilterTree::Filter(given), rule("n", Condition::Equals(Value::Int(3)))]
        })
    );
}

#[ui::test]
fn groups_stop_at_the_nesting_limit(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    build(cx);
    // Each time into the group added last, past where groups stop.
    for depth in 0..BUILDER_DEPTH + 4 {
        let path = vec![0; depth];
        cx.update(|window, cx| {
            view.update(cx, |view, cx| view.builder_add(&path, true, window, cx))
        });
    }
    settle(cx);
    press(cx, "builder-apply");
    assert_eq!(tree(&view, cx).map(|tree| tree.depth()), Some(BUILDER_DEPTH));
    assert_eq!(rows(&view, cx), 3, "empty groups keep every row");
}

#[ui::test]
fn a_tree_deeper_than_the_builder_draws_is_kept(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    let mut deep = rule("n", Condition::AtMost(Value::Int(6)));
    for _ in 0..MAX_FILTER_DEPTH - 1 {
        deep = FilterTree::Group { any: false, parts: vec![deep] };
    }
    assert!(with(&view, cx, |state, cx| state.set_filter_tree(Some(deep.clone()), cx)));
    build(cx);
    press(cx, "builder-apply");
    assert_eq!(tree(&view, cx), Some(deep));
    assert_eq!(rows(&view, cx), 6);
}
