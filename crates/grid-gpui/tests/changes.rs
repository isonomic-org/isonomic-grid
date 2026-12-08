// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a host takes from the grid to save: the view's own changes,
//! in order, each once, and none that came from elsewhere.

extern crate ui as gpui;

mod common;

use common::{open, settle};
use grid_core::{Change, ColumnId, Edit, Value};
use grid_gpui::{GridState, GridView};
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

fn cell(change: &Change) -> Option<(Value, Value)> {
    match change {
        Change::Cell { old, new, .. } => Some((old.clone(), new.clone())),
        _ => None,
    }
}

#[ui::test]
fn edits_undo_and_redo_are_handed_over_once_in_order(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    assert!(with(&view, cx, |state, _| state.take_changes()).is_empty());

    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "42", cx)).unwrap();
    with(&view, cx, |state, cx| state.undo(cx));
    with(&view, cx, |state, cx| state.redo(cx));
    let changes = with(&view, cx, |state, _| state.take_changes());
    let cells: Vec<_> = changes.iter().filter_map(cell).collect();
    assert_eq!(
        cells,
        [
            (Value::Int(3), Value::Int(42)),
            (Value::Int(42), Value::Int(3)),
            (Value::Int(3), Value::Int(42)),
        ]
    );
    assert!(with(&view, cx, |state, _| state.take_changes()).is_empty());
}

#[ui::test]
fn changes_from_elsewhere_are_not_handed_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "7", cx)).unwrap();
    let id = with(&view, cx, |state, _| state.row_id(1)).unwrap();
    let theirs = Edit::SetCell { row: id, column: ColumnId::new("n"), value: Value::Int(99) };
    with(&view, cx, |state, cx| state.receive(&[theirs], 0, cx));
    with(&view, cx, |state, cx| state.insert_row(true, cx));

    let changes = with(&view, cx, |state, _| state.take_changes());
    assert_eq!(changes.len(), 2, "{changes:?}");
    assert_eq!(cell(&changes[0]), Some((Value::Int(3), Value::Int(7))));
    assert!(matches!(changes[1], Change::Inserted { .. }));
    let theirs = with(&view, cx, |state, _| state.table().row_of(id)).unwrap();
    assert_eq!(with(&view, cx, |state, _| state.table().get(theirs, 2)), Value::Int(99));
}
