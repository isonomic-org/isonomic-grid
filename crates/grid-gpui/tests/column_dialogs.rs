// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Inserting and deleting a column from its menu, in a headless window
//! with the component library's root: the dialogs, what they ask and
//! say, and the undoable change each makes.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{keys, settle};
use grid_core::*;
use grid_gpui::{DeleteColumn, GridState, GridView, InsertColumn};
use ui::component::Root;
use ui::{AppContext as _, Entity, Focusable as _, Modifiers, TestAppContext, VisualTestContext};

/// A grid of two columns, the second with one empty cell, in a root.
fn open_root(cx: &mut TestAppContext) -> (Entity<GridView>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let mut table = Table::new(vec![
        ColumnSpec::new("amount", "Amount", ColumnType::Text),
        ColumnSpec::new("note", "Note", ColumnType::Text),
    ]);
    for (amount, note) in [("1", "a"), ("2", ""), ("3", "c")] {
        let note = if note.is_empty() { Value::Null } else { Value::text(note) };
        table.push(&[Value::text(amount), note]).unwrap();
    }
    let slot = Rc::new(RefCell::new(None));
    let put = slot.clone();
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| {
            let mut state = GridState::new(table, cx);
            state.set_column_editing(true, cx);
            state
        });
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

fn act(cx: &mut VisualTestContext, action: impl ui::Action) {
    cx.dispatch_action(action);
    settle(cx);
    settle(cx);
}

fn columns(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
) -> Vec<(String, String, ColumnType)> {
    view.read_with(cx, |view, cx| {
        let specs = view.state().read(cx).table().specs().to_vec();
        specs.into_iter().map(|spec| (spec.id.as_str().to_owned(), spec.title, spec.ty)).collect()
    })
}

fn undo(view: &Entity<GridView>, cx: &mut VisualTestContext) {
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.undo(cx)));
    settle(cx);
}

fn titled(id: &str, title: &str, ty: ColumnType) -> (String, String, ColumnType) {
    (id.to_owned(), title.to_owned(), ty)
}

#[ui::test]
fn the_insert_dialog_asks_the_title_and_type(cx: &mut TestAppContext) {
    let (view, cx) = open_root(cx);
    act(cx, InsertColumn);
    assert!(cx.debug_bounds("insert-dialog").is_some(), "the dialog is open");
    assert_eq!(columns(&view, cx).len(), 2, "nothing is inserted before it is confirmed");
    // The title field has the keyboard, holding the free title.
    keys(cx, "secondary-a");
    cx.simulate_input("Price");
    settle(cx);
    press(cx, "insert-type-2");
    press(cx, "insert-confirm");
    assert!(cx.debug_bounds("insert-dialog").is_none(), "the dialog closed");
    assert_eq!(
        columns(&view, cx),
        [
            titled("amount", "Amount", ColumnType::Text),
            titled("Price", "Price", ColumnType::Float),
            titled("note", "Note", ColumnType::Text),
        ]
    );
    let active = view.read_with(cx, |view, cx| view.state().read(cx).selection().active.column);
    assert_eq!(active, 1, "the new column's first cell is active");
    undo(&view, cx);
    assert_eq!(columns(&view, cx).len(), 2, "undo takes it out");

    // Enter in the title inserts the free title as text.
    act(cx, InsertColumn);
    keys(cx, "enter");
    settle(cx);
    assert!(cx.debug_bounds("insert-dialog").is_none());
    assert!(columns(&view, cx).contains(&titled("Column 3", "Column 3", ColumnType::Text)));

    // Cancel inserts nothing.
    act(cx, InsertColumn);
    press(cx, "insert-cancel");
    assert!(cx.debug_bounds("insert-dialog").is_none());
    assert_eq!(columns(&view, cx).len(), 3);
}

#[ui::test]
fn an_inserted_columns_id_is_new_and_its_title_bounded(cx: &mut TestAppContext) {
    let (view, cx) = open_root(cx);
    let insert = |title: &str, view: &Entity<GridView>, cx: &mut VisualTestContext| {
        let title = title.to_owned();
        view.update(cx, |view, cx| {
            view.state()
                .update(cx, |state, cx| state.insert_column_as(0, &title, ColumnType::Int, cx))
        })
    };
    assert_eq!(insert("note", &view, cx), Ok(ColumnId::new("note 2")));
    assert_eq!(insert("  ", &view, cx), Ok(ColumnId::new("Column 4")));
    let long = "x".repeat(grid_core::limits::MAX_TITLE_CHARS + 1);
    assert!(insert(&long, &view, cx).is_err());
    assert_eq!(columns(&view, cx).len(), 4);
}

#[ui::test]
fn the_delete_dialog_confirms_and_counts_the_values_lost(cx: &mut TestAppContext) {
    let (view, cx) = open_root(cx);
    common::click(&view, cx, 0, 1, Modifiers::none());
    let lost = view.read_with(cx, |view, cx| view.state().read(cx).delete_preview(1));
    assert_eq!(lost, Ok(2), "the empty cell is not counted");
    act(cx, DeleteColumn);
    assert!(cx.debug_bounds("delete-dialog").is_some(), "the dialog is open");
    press(cx, "delete-cancel");
    assert!(cx.debug_bounds("delete-dialog").is_none());
    assert_eq!(columns(&view, cx).len(), 2, "cancel deletes nothing");

    act(cx, DeleteColumn);
    press(cx, "delete-confirm");
    assert!(cx.debug_bounds("delete-dialog").is_none());
    assert_eq!(columns(&view, cx), [titled("amount", "Amount", ColumnType::Text)]);
    // Undo puts the column and its values back.
    undo(&view, cx);
    assert_eq!(columns(&view, cx).len(), 2);
    let note = view.read_with(cx, |view, cx| view.state().read(cx).table().get(2, 1));
    assert_eq!(note, Value::text("c"));

    // The last column has no delete to confirm.
    act(cx, DeleteColumn);
    press(cx, "delete-confirm");
    act(cx, DeleteColumn);
    assert!(cx.debug_bounds("delete-dialog").is_none());
}
