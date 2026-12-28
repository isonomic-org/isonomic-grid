// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Adding and deleting rows: the count said to assistive technology,
//! the dialog that asks before deleting more rows than the threshold,
//! and deleting every row a filter keeps as one step of undo.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{keys, open, settle, table};
use grid_core::{ColumnId, Compare, Filter, Value};
use grid_gpui::{DeleteRows, GridEvent, GridState, GridView};
use ui::component::Root;
use ui::{AppContext as _, Entity, Focusable as _, Modifiers, TestAppContext, VisualTestContext};

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    view.update(cx, |view, cx| view.state().update(cx, f))
}

fn said(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Option<String> {
    with(view, cx, |state, _| state.last_announcement().map(str::to_owned))
}

fn rows(view: &Entity<GridView>, cx: &mut VisualTestContext) -> usize {
    with(view, cx, |state, _| state.table().len())
}

/// A grid of 12 rows in a window with the component library's root,
/// which can show dialogs.
fn open_root(cx: &mut TestAppContext) -> (Entity<GridView>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let slot = Rc::new(RefCell::new(None));
    let put = slot.clone();
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| GridState::new(table(12), cx));
        let grid = cx.new(|cx| GridView::new(state, cx));
        window.focus(&grid.focus_handle(cx), cx);
        *put.borrow_mut() = Some(grid.clone());
        Root::new(grid, window, cx)
    });
    settle(vcx);
    let grid = slot.borrow().clone().expect("the grid was made");
    (grid, vcx)
}

fn press(cx: &mut VisualTestContext, selector: &'static str) {
    let at = cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is drawn"));
    cx.simulate_mouse_move(at.center(), None, Modifiers::none());
    cx.simulate_click(at.center(), Modifiers::none());
    settle(cx);
    settle(cx);
}

fn delete_from_keys(cx: &mut VisualTestContext) {
    cx.dispatch_action(DeleteRows);
    settle(cx);
    settle(cx);
}

#[ui::test]
fn rows_added_and_deleted_are_said(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    with(&view, cx, |state, cx| state.insert_row(true, cx));
    assert_eq!(said(&view, cx).as_deref(), Some("Row added"));
    with(&view, cx, |state, cx| state.add_row_at_end(cx));
    assert_eq!(said(&view, cx).as_deref(), Some("Row added"));
    assert_eq!(rows(&view, cx), 14);
    // With no root to ask in, the rows go at once.
    keys(cx, "secondary-home shift-down");
    delete_from_keys(cx);
    assert_eq!(said(&view, cx).as_deref(), Some("2 rows deleted"));
    keys(cx, "secondary-home");
    delete_from_keys(cx);
    assert_eq!(said(&view, cx).as_deref(), Some("1 row deleted"));
    assert_eq!(rows(&view, cx), 11);
}

#[ui::test]
fn deleting_more_rows_than_the_threshold_asks_first(cx: &mut TestAppContext) {
    let (view, cx) = open_root(cx);
    // One row goes without asking.
    delete_from_keys(cx);
    assert!(cx.debug_bounds("delete-rows-dialog").is_none());
    assert_eq!(rows(&view, cx), 11);
    // Two rows ask; Cancel keeps them.
    keys(cx, "shift-down");
    delete_from_keys(cx);
    assert!(cx.debug_bounds("delete-rows-dialog").is_some(), "the dialog asks");
    assert_eq!(rows(&view, cx), 11, "nothing deleted while it asks");
    press(cx, "delete-rows-cancel");
    assert!(cx.debug_bounds("delete-rows-dialog").is_none());
    assert_eq!(rows(&view, cx), 11);
    // Asked again, Delete deletes them and says so.
    delete_from_keys(cx);
    press(cx, "delete-rows-confirm");
    assert!(cx.debug_bounds("delete-rows-dialog").is_none());
    assert_eq!(rows(&view, cx), 9);
    assert_eq!(said(&view, cx).as_deref(), Some("2 rows deleted"));
    // A higher threshold, or none, deletes at once.
    with(&view, cx, |state, _| state.set_delete_confirm_rows(Some(2)));
    keys(cx, "shift-down");
    delete_from_keys(cx);
    assert!(cx.debug_bounds("delete-rows-dialog").is_none());
    assert_eq!(rows(&view, cx), 7);
    with(&view, cx, |state, _| state.set_delete_confirm_rows(None));
    assert_eq!(with(&view, cx, |state, _| state.delete_confirm_rows()), None);
    keys(cx, "shift-down shift-down");
    delete_from_keys(cx);
    assert_eq!(rows(&view, cx), 4);
}

#[ui::test]
fn rows_a_filter_keeps_are_deleted_as_one_step(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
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
    // Rows the view filters out are deleted too.
    with(&view, cx, |state, cx| state.set_search("row 000001", cx));
    let infra = Filter::Is {
        column: ColumnId::new("team"),
        compare: Compare::Eq,
        value: Value::text("infra"),
    };
    assert_eq!(with(&view, cx, |state, cx| state.delete_rows_where(&infra, cx)), 4);
    assert_eq!(said(&view, cx).as_deref(), Some("4 rows deleted"));
    assert_eq!(rows(&view, cx), 8);
    let teams: Vec<Value> =
        with(&view, cx, |state, _| (0..8).map(|row| state.table().get(row, 1)).collect());
    assert!(!teams.contains(&Value::text("infra")));
    // One undo brings every one back, in its place.
    with(&view, cx, |state, cx| state.undo(cx));
    assert_eq!(rows(&view, cx), 12);
    let back = with(&view, cx, |state, _| state.table().get(2, 1));
    assert_eq!(back, Value::text("infra"));
    // None kept deletes nothing and is no step.
    let none = Filter::Is {
        column: ColumnId::new("team"),
        compare: Compare::Eq,
        value: Value::text("nobody"),
    };
    assert_eq!(with(&view, cx, |state, cx| state.delete_rows_where(&none, cx)), 0);
    assert_eq!(rows(&view, cx), 12);
    // A filter the table cannot answer is refused.
    let unknown = Filter::IsNull { column: ColumnId::new("missing") };
    assert_eq!(with(&view, cx, |state, cx| state.delete_rows_where(&unknown, cx)), 0);
    assert_eq!(rows(&view, cx), 12);
    assert!(refused.borrow().iter().any(|why| why.starts_with("could not delete")));
}
