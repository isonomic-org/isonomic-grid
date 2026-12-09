// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What is read of the rows shown while a big table's rows are worked
//! out: rows moved by an edit read where they are, a saved view finds
//! its rows, a row added under a filter that hides it leaves the
//! selection, a group toggled twice is as it was, and a pivot that
//! waits is laid out at once when the background is turned off.

extern crate ui as gpui;

mod background_support;

use background_support::*;
use grid_core::*;
use grid_gpui::GridState;
use grid_interact::Cell;
use ui::{Entity, TestAppContext};

fn sorted() -> ViewQuery {
    ViewQuery { sort: vec![sort("n", Direction::Ascending)], ..Default::default() }
}

fn click(cx: &mut TestAppContext, state: &Entity<GridState>, row: usize, column: usize) {
    state.update(cx, |state, cx| state.click(Cell { row, column }, false, false, cx));
}

fn active_id(cx: &mut TestAppContext, state: &Entity<GridState>) -> Option<RowId> {
    state.update(cx, |state, _| state.row_id(state.selection().active.row))
}

#[ui::test]
fn rows_moved_by_an_edit_are_read_where_they_are(cx: &mut TestAppContext) {
    let at_once = grid(cx, None);
    let behind = grid(cx, Some(1));
    set(cx, &behind, &sorted());
    cx.run_until_parked();
    // Deleting the table's first row moves every other row up by one.
    let first = table().row_id(0).unwrap();
    let edits = [Edit::DeleteRow { row: first }];
    behind.update(cx, |state, cx| state.receive(&edits, 0, cx));
    assert!(behind.read_with(cx, |state, _| state.is_computing()));
    let shown = result(cx, &behind);
    let table = behind.read_with(cx, |state, _| state.table().clone());
    for row in &shown.rows {
        if let grid_query::ViewRow::Data { row, id, .. } = row {
            assert_eq!(table.row_id(*row as usize), Some(*id));
        }
    }
    assert_eq!(shown.rows.len(), ROWS - 1);
    // The figures of a selection are those of the rows it covers.
    let pick = |state: &Entity<GridState>, cx: &mut TestAppContext| {
        click(cx, state, 0, 2);
        state.update(cx, |state, cx| state.click(Cell { row: 40, column: 2 }, true, false, cx));
        state.update(cx, |state, _| state.status_text().figures)
    };
    let figures = pick(&behind, cx);
    set(cx, &at_once, &sorted());
    at_once.update(cx, |state, cx| state.receive(&edits, 0, cx));
    assert_eq!(figures, pick(&at_once, cx));
    cx.run_until_parked();
    assert_eq!(rows(cx, &behind), rows(cx, &at_once));
}

#[ui::test]
fn a_saved_view_finds_its_rows_while_they_are_worked_out(cx: &mut TestAppContext) {
    let at_once = grid(cx, None);
    let behind = grid(cx, Some(1));
    let narrow = ViewQuery {
        filter: Some(Filter::Is { column: col("n"), compare: Compare::Lt, value: Value::Int(-95) }),
        ..sorted()
    };
    set(cx, &at_once, &narrow);
    click(cx, &at_once, 5, 1);
    let saved = at_once.update(cx, |state, _| state.view_state());
    let wanted = active_id(cx, &at_once);
    // The rows shown hide the row the view's active cell is on, and the
    // view's own query is being worked out when it is restored.
    let other = ViewQuery {
        filter: Some(Filter::Is { column: col("n"), compare: Compare::Gt, value: Value::Int(0) }),
        ..sorted()
    };
    set(cx, &behind, &other);
    cx.run_until_parked();
    set(cx, &behind, &narrow);
    assert!(behind.read_with(cx, |state, _| state.is_computing()));
    let skipped = behind.update(cx, |state, cx| state.set_view_state(&saved, cx));
    assert!(skipped.is_empty(), "{skipped:?}");
    assert_eq!(active_id(cx, &behind), wanted);
    cx.run_until_parked();
    assert_eq!(active_id(cx, &behind), wanted);
}

#[ui::test]
fn a_row_added_that_the_filter_hides_leaves_the_selection(cx: &mut TestAppContext) {
    let behind = grid(cx, Some(1));
    let shown = ViewQuery {
        filter: Some(Filter::Is { column: col("n"), compare: Compare::Gt, value: Value::Int(0) }),
        ..sorted()
    };
    set(cx, &behind, &shown);
    cx.run_until_parked();
    click(cx, &behind, 3, 1);
    let before = active_id(cx, &behind);
    let added = behind.update(cx, |state, cx| state.insert_row(true, cx));
    assert!(added.is_some());
    cx.run_until_parked();
    assert_eq!(active_id(cx, &behind), before);
}

#[ui::test]
fn a_group_toggled_twice_meanwhile_is_as_it_was(cx: &mut TestAppContext) {
    let at_once = grid(cx, None);
    let behind = grid(cx, Some(1));
    let grouped = ViewQuery { group_by: vec![col("team")], ..Default::default() };
    for state in [&at_once, &behind] {
        set(cx, state, &grouped);
        cx.run_until_parked();
        state.update(cx, |state, cx| state.toggle_group(0, cx));
        state.update(cx, |state, cx| state.toggle_group(0, cx));
    }
    assert!(behind.read_with(cx, |state, _| state.is_computing()));
    cx.run_until_parked();
    assert_eq!(rows(cx, &behind), rows(cx, &at_once));
    let open = |state: &Entity<GridState>, cx: &mut TestAppContext| {
        state.read_with(cx, |state, _| state.query().expanded.clone())
    };
    assert_eq!(open(&behind, cx), open(&at_once, cx));
    assert!(grid_core::OpenGroups::new(&open(&behind, cx)).is_open(&[Value::text("core")]));
}

#[ui::test]
fn a_pivot_that_waits_is_laid_out_at_once_when_the_background_is_off(cx: &mut TestAppContext) {
    let at_once = grid(cx, None);
    let behind = grid(cx, Some(1));
    let expected = pivot(cx, &at_once).borrow_mut().take().unwrap();
    let laid = pivot(cx, &behind);
    assert!(laid.borrow().is_none());
    behind.update(cx, |state, cx| state.set_background_rows(None, cx));
    assert!(!behind.read_with(cx, |state, _| state.is_computing()));
    assert_eq!(laid.borrow_mut().take().expect("laid out at once"), expected);
    cx.run_until_parked();
    assert!(laid.borrow().is_none(), "given once");
}
