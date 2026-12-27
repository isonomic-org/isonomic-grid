// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Responsive columns, in headless windows: on a narrow grid the
//! columns with the lowest priority fold into a band under each row.

extern crate ui as gpui;

mod common;

use common::{open, settle};
use grid_core::*;
use grid_gpui::{GridState, GridView};
use ui::{Entity, TestAppContext, VisualTestContext, px, size};

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    settle(cx);
    out
}

fn names(ids: Vec<ColumnId>) -> Vec<String> {
    ids.iter().map(|id| id.as_str().to_owned()).collect()
}

fn shown(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<String> {
    names(view.read_with(cx, |view, cx| view.state().read(cx).shown_columns()))
}

fn folded(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<String> {
    names(view.read_with(cx, |view, cx| view.state().read(cx).folded_columns()))
}

/// Name, team and n, each ten rems, with n folding first and team next.
fn prioritised(cx: &mut TestAppContext) -> (Entity<GridView>, &mut VisualTestContext) {
    let (view, cx) = open(cx, 20);
    with(&view, cx, |state, cx| {
        (0..3).for_each(|at| state.set_width(at, 10.0, cx));
        state.set_column_priority(&ColumnId::new("team"), Some(1), cx);
        state.set_column_priority(&ColumnId::new("n"), Some(2), cx);
    });
    (view, cx)
}

fn width(cx: &mut VisualTestContext, columns: f32) {
    let rem = cx.update(|window, _| f32::from(window.rem_size()));
    cx.simulate_resize(size(px(columns * 10.0 * rem), px(400.)));
    settle(cx);
    settle(cx);
}

#[ui::test]
fn narrowing_the_window_folds_low_priority_columns_and_shows_expand_controls(
    cx: &mut TestAppContext,
) {
    let (view, cx) = prioritised(cx);
    width(cx, 4.0);
    assert!(folded(&view, cx).is_empty());
    width(cx, 2.5);
    assert_eq!(shown(&view, cx), ["name", "team"]);
    assert_eq!(folded(&view, cx), ["n"]);
    // Each row's band of folded columns opens and closes from its
    // first cell, which says whether it is open.
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    settle(cx);
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let first = nodes.iter().find(|node| node.row == Some(0) && node.column == 0).unwrap();
    assert_eq!(first.expanded, Some(false));
    width(cx, 1.5);
    assert_eq!(folded(&view, cx), ["team", "n"]);
    // Neither column is one the user hid.
    let hidden = view.read_with(cx, |view, cx| view.state().read(cx).hidden_columns());
    assert!(hidden.is_empty(), "{hidden:?}");
}

#[ui::test]
fn expanding_a_row_shows_the_folded_values(cx: &mut TestAppContext) {
    let (view, cx) = prioritised(cx);
    width(cx, 1.5);
    let below = view.read_with(cx, |view, _| view.cell_bounds(1, 0)).unwrap();
    assert!(with(&view, cx, |state, cx| state.toggle_detail(0, cx)));
    settle(cx);
    let id = with(&view, cx, |state, _| state.row_id(0)).unwrap();
    let values = with(&view, cx, |state, _| state.folded_values(id));
    let n = with(&view, cx, |state, _| {
        let row = state.table().row_of(id).unwrap();
        state.table().get(row, 2)
    });
    assert_eq!(values[0].0, "Team");
    let Value::Int(n) = n else { panic!("n is a number") };
    assert_eq!(values[1], ("N".to_owned(), n.to_string()));
    // The band is a line per folded column, so the next row moves down
    // by two rows' height.
    let moved = view.read_with(cx, |view, _| view.cell_bounds(1, 0)).unwrap();
    let step = f32::from(moved.origin.y - below.origin.y);
    let row = f32::from(below.size.height);
    assert!((step - 2.0 * row).abs() < 1.0, "moved {step} for rows {row} tall");
}

#[ui::test]
fn widening_restores_columns_in_priority_order_in_their_places(cx: &mut TestAppContext) {
    let (view, cx) = prioritised(cx);
    with(&view, cx, |state, cx| state.set_width(1, 12.0, cx));
    width(cx, 1.5);
    assert_eq!(shown(&view, cx), ["name"]);
    width(cx, 2.4);
    assert_eq!(shown(&view, cx), ["name", "team"]);
    width(cx, 4.0);
    assert_eq!(shown(&view, cx), ["name", "team", "n"]);
    assert_eq!(with(&view, cx, |state, _| state.widths()[1]), 12.0);
}

#[ui::test]
fn a_width_just_past_the_fold_does_not_unfold(cx: &mut TestAppContext) {
    let (view, cx) = prioritised(cx);
    width(cx, 2.9);
    assert_eq!(folded(&view, cx), ["n"]);
    // Wide enough for all three, without the slack to spare.
    width(cx, 3.02);
    assert_eq!(folded(&view, cx), ["n"]);
    width(cx, 2.98);
    assert_eq!(folded(&view, cx), ["n"]);
    width(cx, 3.2);
    assert!(folded(&view, cx).is_empty());
}

#[ui::test]
fn pinned_columns_never_fold(cx: &mut TestAppContext) {
    let (view, cx) = prioritised(cx);
    with(&view, cx, |state, cx| state.pin_columns(0, 1, cx));
    width(cx, 2.5);
    assert_eq!(folded(&view, cx), ["team"]);
}

#[ui::test]
fn a_saved_view_keeps_folded_columns_and_the_sort_on_one_applies(cx: &mut TestAppContext) {
    let (view, cx) = prioritised(cx);
    with(&view, cx, |state, cx| state.sort(2, Some(Direction::Descending), cx));
    width(cx, 2.5);
    assert_eq!(folded(&view, cx), ["n"]);
    let saved = with(&view, cx, |state, _| state.view_state());
    let columns: Vec<&str> = saved.columns.iter().map(|layout| layout.column.as_str()).collect();
    assert_eq!(columns, ["name", "team", "n"]);
    // The sort by the folded column still orders the rows.
    let first = with(&view, cx, |state, _| state.row_id(0)).unwrap();
    let n = with(&view, cx, |state, _| {
        let row = state.table().row_of(first).unwrap();
        state.table().get(row, 2)
    });
    let int = |value: Value| match value {
        Value::Int(n) => n,
        _ => i64::MIN,
    };
    let most = with(&view, cx, |state, _| (0..20).map(|row| int(state.table().get(row, 2))).max());
    assert_eq!(Some(int(n)), most);
}

#[ui::test]
fn the_active_cell_on_a_folded_column_goes_to_its_neighbour(cx: &mut TestAppContext) {
    let (view, cx) = prioritised(cx);
    common::click(&view, cx, 2, 2, ui::Modifiers::none());
    width(cx, 2.5);
    let at = common::active(&view, cx);
    assert_eq!((at.row, at.column), (2, 1));
}
