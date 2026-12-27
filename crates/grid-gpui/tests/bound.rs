// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A grid bound to rows the app keeps: the app's changes show without
//! a refresh call, the grid's edits reach the app's rows, and a
//! replace or a change of columns keeps what it can by ID.

extern crate ui as gpui;

mod common;

use common::{open_table, settle};
use grid_core::{BoundRows, ColumnId, ColumnSpec, ColumnType, Table, Value};
use grid_gpui::{GridState, GridView};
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

fn schema() -> Vec<ColumnSpec> {
    vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]
}

fn rows(count: i64) -> BoundRows {
    let rows = BoundRows::new(schema());
    for n in 0..count {
        rows.push(vec![Value::text(&format!("r{n}")), Value::Int(n)]);
    }
    rows
}

fn bound<'a>(
    cx: &'a mut TestAppContext,
    rows: &BoundRows,
) -> (Entity<GridView>, &'a mut VisualTestContext) {
    let (view, cx) = open_table(cx, Table::new(Vec::new()));
    with(&view, cx, |state, cx| state.bind_rows(rows, cx));
    (view, cx)
}

fn cell(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize, column: usize) -> String {
    with(view, cx, |state, _| state.cell_text(row, column))
}

fn count(view: &Entity<GridView>, cx: &mut VisualTestContext) -> usize {
    with(view, cx, |state, _| state.row_count())
}

fn n() -> ColumnId {
    ColumnId::new("n")
}

#[ui::test]
fn the_apps_changes_show_without_a_refresh(cx: &mut TestAppContext) {
    let rows = rows(3);
    let (view, cx) = bound(cx, &rows);
    assert_eq!(count(&view, cx), 3);
    assert!(with(&view, cx, |state, _| state.is_bound()));

    let ids = rows.ids();
    rows.set(ids[1], &n(), Value::Int(42));
    let added = rows.push(vec![Value::text("new"), Value::Int(7)]);
    rows.remove(ids[0]);
    // Nobody tells the grid; the next turn of the loop does.
    settle(cx);
    assert_eq!(count(&view, cx), 3);
    assert_eq!(cell(&view, cx, 0, 1), "42");
    assert_eq!(with(&view, cx, |state, _| state.row_id(2)), Some(added));
    // Changes from the app are not steps of the grid's undo.
    assert!(!with(&view, cx, |state, _| state.can_undo()));
}

#[ui::test]
fn many_changes_in_one_turn_come_as_one_batch(cx: &mut TestAppContext) {
    let rows = rows(2);
    let (view, cx) = bound(cx, &rows);
    let id = rows.ids()[0];
    for value in 0..500 {
        rows.set(id, &n(), Value::Int(value));
    }
    settle(cx);
    assert_eq!(cell(&view, cx, 0, 1), "499");
    let version = with(&view, cx, |state, _| state.table().version());
    rows.set(id, &n(), Value::Int(1));
    rows.set(id, &n(), Value::Int(2));
    settle(cx);
    assert_eq!(cell(&view, cx, 0, 1), "2");
    assert_eq!(with(&view, cx, |state, _| state.table().version()), version + 1, "one batch");
}

#[ui::test]
fn the_grids_edits_reach_the_apps_rows(cx: &mut TestAppContext) {
    let rows = rows(2);
    let (view, cx) = bound(cx, &rows);
    let id = rows.ids()[1];
    with(&view, cx, |state, cx| state.set_cell_text(1, 1, "9", cx)).unwrap();
    assert_eq!(rows.get(id, &n()), Some(Value::Int(9)));
    // Undo goes back through the same store, and back to the app.
    with(&view, cx, |state, cx| state.undo(cx));
    assert_eq!(rows.get(id, &n()), Some(Value::Int(1)));
    // A row the grid adds is the app's too, and the app's next row
    // takes a new ID.
    let added = with(&view, cx, |state, cx| state.add_row_at_end(cx)).unwrap();
    assert!(rows.ids().contains(&added));
    let pushed = rows.push(vec![Value::text("x"), Value::Int(0)]);
    assert_ne!(pushed, added);
    settle(cx);
    assert_eq!(count(&view, cx), 4);
    // Nothing the grid wrote came back to it as the app's change.
    assert!(with(&view, cx, |state, _| state.can_undo()));
}

#[ui::test]
fn a_replace_keeps_the_selection_by_id(cx: &mut TestAppContext) {
    let rows = rows(3);
    let (view, cx) = bound(cx, &rows);
    let ids = rows.ids();
    with(&view, cx, |state, cx| state.click(Cell { row: 2, column: 1 }, false, false, cx));
    // The third row comes first now, and a new row is added.
    rows.replace(vec![
        (Some(ids[2]), vec![Value::text("r2"), Value::Int(20)]),
        (None, vec![Value::text("z"), Value::Int(0)]),
        (Some(ids[0]), vec![Value::text("r0"), Value::Int(0)]),
    ]);
    settle(cx);
    assert_eq!(count(&view, cx), 3);
    assert_eq!(cell(&view, cx, 0, 1), "20");
    assert_eq!(with(&view, cx, |state, _| state.selected_rows()), vec![ids[2]]);
}

#[ui::test]
fn a_change_of_columns_keeps_the_shown_ones_by_id(cx: &mut TestAppContext) {
    let rows = rows(2);
    let (view, cx) = bound(cx, &rows);
    rows.set_schema(vec![
        ColumnSpec::new("n", "N", ColumnType::Int),
        ColumnSpec::new("note", "Note", ColumnType::Text),
    ]);
    settle(cx);
    assert_eq!(with(&view, cx, |state, _| state.column_count()), 2);
    assert_eq!(cell(&view, cx, 1, 0), "1");
    assert_eq!(cell(&view, cx, 1, 1), "");
}

#[ui::test]
fn unknown_rows_are_passed_over_and_counted(cx: &mut TestAppContext) {
    let rows = rows(2);
    let (view, cx) = bound(cx, &rows);
    let id = rows.ids()[0];
    rows.set(id, &n(), Value::Int(5));
    // The grid deleted the row before it heard of the change.
    with(&view, cx, |state, cx| {
        state.click(Cell { row: 0, column: 0 }, false, false, cx);
        state.delete_rows(cx)
    });
    settle(cx);
    assert_eq!(count(&view, cx), 1);
    assert!(!rows.set(id, &n(), Value::Int(6)), "the app's rows lost it too");
    assert_eq!(rows.skipped(), 1);
}

#[ui::test]
fn dropped_rows_leave_what_the_grid_last_had(cx: &mut TestAppContext) {
    let rows = rows(2);
    let (view, cx) = bound(cx, &rows);
    drop(rows);
    settle(cx);
    assert!(!with(&view, cx, |state, _| state.is_bound()));
    assert_eq!(count(&view, cx), 2);
    assert_eq!(cell(&view, cx, 1, 0), "r1");
}

#[ui::test]
fn an_open_editor_keeps_its_text(cx: &mut TestAppContext) {
    let rows = rows(2);
    let (view, cx) = bound(cx, &rows);
    with(&view, cx, |state, cx| {
        state.click(Cell { row: 0, column: 1 }, false, false, cx);
        state.begin_edit(Some("77"), cx)
    });
    rows.set(rows.ids()[0], &n(), Value::Int(3));
    settle(cx);
    let text = with(&view, cx, |state, _| state.editing().map(|editing| editing.text().to_owned()));
    assert_eq!(text.as_deref(), Some("77"));
}
