// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The view's filter changes undone and redone as steps of their own,
//! from the filter panel, apart from the edits' undo.

extern crate ui as gpui;

mod common;

use common::{keys, open, settle};
use grid_core::{ColumnId, Condition, Filter, FilterTree, Value};
use grid_gpui::{GridState, GridView};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

fn press(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is not drawn"));
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
    cx.simulate_click(bounds.center(), Modifiers::default());
    settle(cx);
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

fn rows(view: &Entity<GridView>, cx: &mut VisualTestContext) -> usize {
    with(view, cx, |state, _| state.row_count())
}

#[ui::test]
fn clear_all_comes_back_whole_in_one_step(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    with(&view, cx, |state, cx| {
        let n = Condition::Greater(Value::Int(3));
        assert!(state.set_column_filter(&ColumnId::new("n"), Some(n), cx));
        let team = Condition::InSet(vec![Value::text("core"), Value::text("apps")]);
        state.try_column_section(&ColumnId::new("team"), true, Some(team), cx).unwrap();
        let tree = FilterTree::Filter(Filter::IsNull { column: ColumnId::new("name") });
        state.set_filter_tree(Some(tree), cx);
    });
    let before = with(&view, cx, |state, _| state.view_state());
    let kept = rows(&view, cx);
    assert!(with(&view, cx, |state, _| state.can_undo_filters()));

    keys(cx, "secondary-alt-f");
    press(cx, "filter-panel-clear-all");
    assert_eq!(rows(&view, cx), 12);
    // One press of Undo brings every part back.
    press(cx, "filter-panel-undo");
    let after = with(&view, cx, |state, _| state.view_state());
    assert_eq!(after.column_filters, before.column_filters);
    assert_eq!(after.filter_tree, before.filter_tree);
    assert_eq!(rows(&view, cx), kept);
    press(cx, "filter-panel-redo");
    assert_eq!(rows(&view, cx), 12);
    assert!(!with(&view, cx, |state, _| state.can_redo_filters()));

    // Back to before the clear, then the step before it.
    with(&view, cx, |state, cx| state.undo_filters(cx));
    assert_eq!(rows(&view, cx), kept);
    with(&view, cx, |state, cx| state.undo_filters(cx));
    let tree = with(&view, cx, |state, _| state.filter_tree().cloned());
    assert_eq!(tree, None, "the built filter came last, so it goes first");
}

#[ui::test]
fn filter_steps_stay_apart_from_edits(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    with(&view, cx, |state, cx| {
        assert!(state.set_column_filter(
            &ColumnId::new("team"),
            Some(Condition::Contains("co".into())),
            cx
        ))
    });
    with(&view, cx, |state, cx| assert!(state.set_cell_text(0, 2, "99", cx).is_ok()));
    // The edits' undo takes the edit back and leaves the filter.
    with(&view, cx, |state, cx| state.undo(cx));
    assert_eq!(rows(&view, cx), 2);
    assert!(with(&view, cx, |state, _| state.column_filter(&ColumnId::new("team")).is_some()));
    // The filters' undo takes the filter back and leaves the data.
    assert!(with(&view, cx, |state, cx| state.undo_filters(cx)));
    assert_eq!(rows(&view, cx), 6);
    assert!(!with(&view, cx, |state, cx| state.undo_filters(cx)), "nothing more to undo");
    // A new change after an undo leaves nothing to redo.
    with(&view, cx, |state, cx| {
        assert!(state.set_column_filter(
            &ColumnId::new("n"),
            Some(Condition::Less(Value::Int(3))),
            cx
        ))
    });
    assert!(!with(&view, cx, |state, _| state.can_redo_filters()));
}
