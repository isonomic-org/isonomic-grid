// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rows an app keeps, as a grid bound to them takes them.

use std::cell::Cell;
use std::rc::Rc;

use grid_core::{BoundRows, BoundUpdate, Change, ColumnId, ColumnSpec, ColumnType, Value};

fn rows() -> BoundRows {
    BoundRows::new(vec![
        ColumnSpec::new("a", "A", ColumnType::Int),
        ColumnSpec::new("b", "B", ColumnType::Text),
    ])
}

#[test]
fn a_replace_keeps_known_ids_and_comes_whole() {
    let rows = rows();
    let binding = rows.binding();
    let one = rows.push(vec![Value::Int(1)]);
    let ids = rows.replace(vec![
        (None, vec![Value::Int(2)]),
        (Some(one), vec![Value::Int(3)]),
        (Some(one), vec![Value::Int(4)]),
    ]);
    assert_eq!(ids[1], one);
    assert!(ids[0] != one && ids[2] != one && ids[0] != ids[2], "one row per ID");
    let Some(BoundUpdate::Reset(table)) = binding.take() else { unreachable!() };
    assert_eq!(table.len(), 3);
    assert_eq!(table.row_id(1), Some(one));
    assert!(binding.take().is_none());
}

#[test]
fn values_follow_their_columns_when_the_columns_change() {
    let rows = rows();
    let id = rows.push(vec![Value::Int(1), Value::text("x")]);
    rows.set_schema(vec![
        ColumnSpec::new("b", "B", ColumnType::Text),
        ColumnSpec::new("c", "C", ColumnType::Int),
    ]);
    assert_eq!(rows.row(id), Some(vec![Value::text("x"), Value::Null]));
}

#[test]
fn changes_to_rows_or_columns_not_held_are_counted() {
    let rows = rows();
    let id = rows.push(Vec::new());
    assert!(!rows.set(id, &ColumnId::new("zz"), Value::Int(1)));
    assert!(!rows.remove(grid_core::RowId(999)));
    assert_eq!(rows.skipped(), 2);
}

#[test]
fn the_grids_changes_are_written_back_and_not_handed_back() {
    let rows = rows();
    let binding = rows.binding();
    let id = rows.push(vec![Value::Int(1)]);
    assert!(binding.take().is_some(), "the push");
    let table = rows.to_table();
    let changes = vec![Change::Cell {
        row: id,
        column: ColumnId::new("a"),
        old: Value::Int(1),
        new: Value::Int(5),
    }];
    binding.write_back(&changes, &table);
    assert_eq!(rows.get(id, &ColumnId::new("a")), Some(Value::Int(5)));
    assert!(binding.take().is_none());
    binding.write_back(&[Change::Deleted { row: id, values: Vec::new(), before: None }], &table);
    assert!(rows.is_empty());
}

#[test]
fn the_grid_is_woken_by_each_change_and_when_the_rows_go() {
    let rows = rows();
    let binding = rows.binding();
    let woken = Rc::new(Cell::new(0));
    binding.on_change(Rc::new({
        let woken = woken.clone();
        move || woken.set(woken.get() + 1)
    }));
    let id = rows.push(Vec::new());
    rows.set(id, &ColumnId::new("a"), Value::Int(1));
    assert_eq!(woken.get(), 2);
    drop(rows);
    assert_eq!(woken.get(), 3);
    assert!(matches!(binding.take(), Some(BoundUpdate::Dropped)));
}
