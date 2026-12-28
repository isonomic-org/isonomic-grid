// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rows' order held while values change from elsewhere: rows stay
//! put until the user sorts again, and a sort or filter takes the
//! query's order anew.

extern crate ui as gpui;

mod common;

use common::{open, settle, text};
use grid_core::{ColumnId, Condition, Direction, Edit, RowId, Value};
use grid_gpui::{GridState, GridView};
use ui::test::TestQueryExt as _;
use ui::{Entity, Modifiers, Role, TestAppContext, VisualTestContext};

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    settle(cx);
    out
}

/// The first rows' names, top down.
fn names(view: &Entity<GridView>, cx: &mut VisualTestContext, rows: usize) -> Vec<String> {
    (0..rows).map(|row| text(view, cx, row, 0)).collect()
}

/// Sets the N of a row, by its ID, as a change from elsewhere.
fn set_n(view: &Entity<GridView>, cx: &mut VisualTestContext, row: RowId, n: i64) {
    let edit = Edit::SetCell { row, column: ColumnId::new("n"), value: Value::Int(n) };
    with(view, cx, |state, cx| state.receive(&[edit], 0, cx));
}

/// A grid of 10 rows sorted by N ascending: row 000009 (N 1) first.
fn sorted(cx: &mut TestAppContext) -> (Entity<GridView>, &mut VisualTestContext) {
    let (view, cx) = open(cx, 10);
    with(&view, cx, |state, cx| state.sort(2, Some(Direction::Ascending), cx));
    assert_eq!(names(&view, cx, 2), ["row 000009", "row 000008"]);
    (view, cx)
}

fn id_of(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize) -> RowId {
    with(view, cx, |state, _| state.row_id(row)).expect("a data row")
}

#[ui::test]
fn by_default_a_changed_row_moves_to_its_place_at_once(cx: &mut TestAppContext) {
    let (view, cx) = sorted(cx);
    let first = id_of(&view, cx, 0);
    set_n(&view, cx, first, 100);
    assert_eq!(names(&view, cx, 1), ["row 000008"]);
    assert_eq!(text(&view, cx, 9, 0), "row 000009");
    assert!(!with(&view, cx, |state, _| state.is_order_stale()));
}

#[ui::test]
fn a_held_order_keeps_a_changed_row_in_place_until_sorted_again(cx: &mut TestAppContext) {
    let (view, cx) = sorted(cx);
    with(&view, cx, |state, cx| state.set_hold_order(true, cx));
    let first = id_of(&view, cx, 0);
    set_n(&view, cx, first, 100);
    assert_eq!(names(&view, cx, 2), ["row 000009", "row 000008"], "held in place");
    assert_eq!(text(&view, cx, 0, 2), "100", "with its new value");
    assert!(with(&view, cx, |state, _| state.is_order_stale()));
    // The status bar offers to sort again; a press does.
    let at = cx.update(|window, _| {
        let buttons = window.find_all_by_role(Role::Button);
        buttons.iter().find(|b| b.label() == Some("Sort again")).map(|b| b.bounds().center())
    });
    let at = at.expect("a Sort again button");
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
    settle(cx);
    assert_eq!(names(&view, cx, 1), ["row 000008"]);
    assert_eq!(text(&view, cx, 9, 0), "row 000009");
    assert!(!with(&view, cx, |state, _| state.is_order_stale()));
}

#[ui::test]
fn a_held_order_keeps_rows_the_filter_leaves_and_adds_new_ones_last(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 9);
    let team = ColumnId::new("team");
    with(&view, cx, |state, cx| {
        assert!(state.set_column_filter(&team, Some(Condition::Equals(Value::text("core"))), cx));
        state.set_hold_order(true, cx);
    });
    assert_eq!(names(&view, cx, 3), ["row 000000", "row 000003", "row 000006"]);
    // Row 000003 leaves the team; row 000001 joins it.
    let three = id_of(&view, cx, 1);
    let one = with(&view, cx, |state, _| state.table().row_id(1)).unwrap();
    let edits = [
        Edit::SetCell { row: three, column: team.clone(), value: Value::text("apps") },
        Edit::SetCell { row: one, column: team.clone(), value: Value::text("core") },
    ];
    with(&view, cx, |state, cx| state.receive(&edits, 0, cx));
    let shown = with(&view, cx, |state, _| state.row_count());
    assert_eq!(shown, 4);
    assert_eq!(names(&view, cx, 4), ["row 000000", "row 000003", "row 000006", "row 000001"]);
    // A new filter takes the query's order again.
    with(&view, cx, |state, cx| {
        assert!(state.set_column_filter(&team, Some(Condition::Equals(Value::text("core"))), cx));
        state.sort(2, Some(Direction::Descending), cx);
    });
    assert_eq!(names(&view, cx, 3), ["row 000000", "row 000001", "row 000006"]);
}

#[ui::test]
fn a_held_order_drops_deleted_rows_and_lets_go_when_turned_off(cx: &mut TestAppContext) {
    let (view, cx) = sorted(cx);
    with(&view, cx, |state, cx| state.set_hold_order(true, cx));
    let (first, second) = (id_of(&view, cx, 0), id_of(&view, cx, 1));
    set_n(&view, cx, first, 100);
    with(&view, cx, |state, cx| state.receive(&[Edit::DeleteRow { row: second }], 0, cx));
    assert_eq!(names(&view, cx, 2), ["row 000009", "row 000007"]);
    with(&view, cx, |state, cx| state.set_hold_order(false, cx));
    assert_eq!(names(&view, cx, 1), ["row 000007"]);
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 9);
}
