// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a host takes from the grid to save: the view's own changes,
//! in order, each once, and none that came from elsewhere.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{open, settle};
use grid_core::{Change, ColumnId, Edit, Value};
use grid_gpui::{GridEvent, GridState, GridView};
use grid_interact::Cell;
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

fn pick(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize, column: usize) {
    with(view, cx, |state, cx| state.click(Cell { row, column }, false, false, cx));
}

#[ui::test]
fn pastes_fills_clears_deletes_and_moves_are_handed_over(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    let take = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        with(view, cx, |state, _| state.take_changes())
    };

    pick(&view, cx, 0, 2);
    with(&view, cx, |state, cx| state.paste_text("10\n11", cx));
    let cells: Vec<_> = take(&view, cx).iter().filter_map(cell).collect();
    assert_eq!(cells, [(Value::Int(3), Value::Int(10)), (Value::Int(2), Value::Int(11))]);

    pick(&view, cx, 0, 2);
    assert!(with(&view, cx, |state, cx| state.fill_to(Cell { row: 2, column: 2 }, cx)));
    let changes = take(&view, cx);
    assert!(!changes.is_empty(), "a fill hands over its cells");
    assert!(changes.iter().all(|change| cell(change).is_some()), "{changes:?}");
    let last = changes.iter().filter_map(cell).last().unwrap();
    assert_eq!(last.0, Value::Int(1));

    pick(&view, cx, 1, 2);
    let before = with(&view, cx, |state, _| state.table().get(1, 2));
    with(&view, cx, |state, cx| state.clear_selection(cx));
    let cells: Vec<_> = take(&view, cx).iter().filter_map(cell).collect();
    assert_eq!(cells, [(before, Value::Null)]);

    let first = with(&view, cx, |state, _| state.row_id(0)).unwrap();
    pick(&view, cx, 0, 0);
    with(&view, cx, |state, cx| state.move_rows(3, cx));
    let changes = take(&view, cx);
    assert!(
        matches!(changes.as_slice(), [Change::Moved { row, to: None, .. }] if *row == first),
        "{changes:?}"
    );

    let last = with(&view, cx, |state, _| state.row_id(2)).unwrap();
    pick(&view, cx, 2, 0);
    assert_eq!(with(&view, cx, |state, cx| state.delete_rows(cx)), 1);
    let changes = take(&view, cx);
    assert!(
        matches!(changes.as_slice(), [Change::Deleted { row, .. }] if *row == last),
        "{changes:?}"
    );
    assert!(take(&view, cx).is_empty());
}

#[ui::test]
fn own_changes_survive_a_refused_change_from_elsewhere(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "7", cx)).unwrap();
    let gone = with(&view, cx, |state, _| state.row_id(1)).unwrap();
    pick(&view, cx, 1, 0);
    assert_eq!(with(&view, cx, |state, cx| state.delete_rows(cx)), 1);

    let kept = with(&view, cx, |state, _| state.row_id(0)).unwrap();
    let seen = Rc::new(RefCell::new(Vec::new()));
    let events = seen.clone();
    let state = view.read_with(cx, |view, _| view.state().clone());
    cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &GridEvent, _| events.borrow_mut().push(event.clone()))
            .detach()
    });

    // The second edit names a deleted row, so the source refuses both.
    let n = ColumnId::new("n");
    let theirs = [
        Edit::SetCell { row: kept, column: n.clone(), value: Value::Int(50) },
        Edit::SetCell { row: gone, column: n, value: Value::Int(99) },
    ];
    with(&view, cx, |state, cx| state.receive(&theirs, 0, cx));
    assert!(seen.borrow().iter().any(|e| matches!(e, GridEvent::Refused(_))));
    assert_eq!(with(&view, cx, |state, _| state.table().get(0, 2)), Value::Int(7));

    let changes = with(&view, cx, |state, _| state.take_changes());
    assert_eq!(changes.len(), 2, "{changes:?}");
    assert_eq!(cell(&changes[0]), Some((Value::Int(3), Value::Int(7))));
    assert!(matches!(changes[1], Change::Deleted { row, .. } if row == gone));
    assert!(with(&view, cx, |state, _| state.take_changes()).is_empty());
}
