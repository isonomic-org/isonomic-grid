// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a held fill handle points at and the cell being edited are
//! held by row, so a sort, a filter or a row deleted while they are
//! held never moves them to another row.

extern crate ui as gpui;

mod common;

use common::{click, keys, open, settle, text};
use grid_core::{ColumnId, Condition, Value};
use grid_gpui::{GridState, GridView};
use grid_interact::Cell;
use ui::{
    Entity, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, TestAppContext,
    VisualTestContext,
};

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    settle(cx);
    out
}

/// The numbers column, top to bottom.
fn numbers(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<String> {
    let rows = with(view, cx, |state, _| state.row_count());
    (0..rows).map(|row| text(view, cx, row, 2)).collect()
}

/// Presses the fill handle and drags it over a cell, holding it.
fn hold_handle_over(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize) {
    let from = cx.debug_bounds("fill-handle").expect("the handle is offered").center();
    let to = view.read_with(cx, |view, _| view.cell_bounds(row, 2)).unwrap().center();
    let left = MouseButton::Left;
    cx.simulate_event(MouseDownEvent {
        position: from,
        button: left,
        click_count: 1,
        ..Default::default()
    });
    cx.simulate_event(MouseMoveEvent {
        position: to,
        pressed_button: Some(left),
        ..Default::default()
    });
    settle(cx);
}

fn let_go(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize) {
    let at = view.read_with(cx, |view, _| view.cell_bounds(row, 2)).unwrap().center();
    cx.simulate_event(MouseUpEvent {
        position: at,
        button: MouseButton::Left,
        ..Default::default()
    });
    settle(cx);
}

#[ui::test]
fn a_held_fill_handle_stays_on_its_row_when_the_view_is_sorted(cx: &mut TestAppContext) {
    // N runs from 10 down to 1.
    let (view, cx) = open(cx, 10);
    click(&view, cx, 0, 2, Modifiers::none());
    hold_handle_over(&view, cx, 3);
    // Sorted ascending while held: the selected row (10) is last, the
    // row pointed at (7) is fourth from the end.
    with(&view, cx, |state, cx| state.sort_by(2, cx));
    assert_eq!(numbers(&view, cx)[6], "7");
    let_go(&view, cx, 3);
    // The fill covered the rows from the selected one to the one
    // pointed at, and none other: 10 is copied into 9, 8 and 7.
    with(&view, cx, |state, cx| state.sort_by(2, cx));
    with(&view, cx, |state, cx| state.sort_by(2, cx));
    assert_eq!(numbers(&view, cx), ["10", "10", "10", "10", "6", "5", "4", "3", "2", "1"]);
}

#[ui::test]
fn a_held_fill_handle_points_nowhere_once_its_row_is_gone(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 10);
    click(&view, cx, 0, 2, Modifiers::none());
    hold_handle_over(&view, cx, 3);
    assert!(cx.debug_bounds("fill-preview").is_some());
    // The row pointed at (N = 7) is filtered out while held.
    with(&view, cx, |state, cx| {
        state.set_column_filter(
            &ColumnId::new("n"),
            Some(Condition::NotInSet(vec![Value::Int(7)])),
            cx,
        )
    });
    assert!(cx.debug_bounds("fill-preview").is_none(), "nothing is outlined");
    let_go(&view, cx, 3);
    with(&view, cx, |state, cx| state.clear_filters(cx));
    assert_eq!(numbers(&view, cx), ["10", "9", "8", "7", "6", "5", "4", "3", "2", "1"]);
    assert!(!view.read_with(cx, |view, cx| view.state().read(cx).can_undo()));
}

#[ui::test]
fn an_edit_follows_its_row_through_a_sort(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 10);
    click(&view, cx, 1, 2, Modifiers::none());
    keys(cx, "f2");
    with(&view, cx, |state, cx| state.sort_by(2, cx));
    let cell = with(&view, cx, |state, _| state.editing().map(|editing| editing.cell));
    assert_eq!(cell, Some(Cell { row: 8, column: 2 }), "the editor moved with N = 9");
    keys(cx, "backspace 4 2 enter");
    assert_eq!(text(&view, cx, 9, 2), "42", "the row edited is the one opened, now last");
}

#[ui::test]
fn an_edit_closes_when_its_row_is_gone(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 10);
    click(&view, cx, 1, 2, Modifiers::none());
    keys(cx, "f2");
    assert!(with(&view, cx, |state, _| state.editing().is_some()));
    // The row being edited (N = 9) is filtered out.
    with(&view, cx, |state, cx| {
        state.set_column_filter(
            &ColumnId::new("n"),
            Some(Condition::NotInSet(vec![Value::Int(9)])),
            cx,
        )
    });
    assert!(with(&view, cx, |state, _| state.editing().is_none()), "the editor is closed");
    // What is typed now goes to no row, and no row changed.
    keys(cx, "enter");
    with(&view, cx, |state, cx| state.clear_filters(cx));
    assert_eq!(numbers(&view, cx), ["10", "9", "8", "7", "6", "5", "4", "3", "2", "1"]);

    // A hidden column closes its edit too.
    click(&view, cx, 0, 2, Modifiers::none());
    keys(cx, "f2");
    with(&view, cx, |state, cx| state.hide_column(2, cx));
    assert!(with(&view, cx, |state, _| state.editing().is_none()));
}
