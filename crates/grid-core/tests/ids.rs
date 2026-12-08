// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Row IDs at the top of their range: never repeated, never a panic.

use grid_core::*;

fn table() -> Table {
    Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)])
}

#[test]
fn restoring_the_largest_row_id_is_refused() {
    let mut table = table();
    assert_eq!(table.restore(RowId(u64::MAX), &[]), Err(SourceError::Limit("row IDs")));
    assert!(table.is_empty());
    assert_eq!(table.push(&[]), Ok(RowId(1)));
}

#[test]
fn the_last_row_id_is_handed_out_once() {
    let mut table = table();
    table.restore(RowId(u64::MAX - 2), &[Value::Int(1)]).unwrap();
    assert_eq!(table.push(&[]), Ok(RowId(u64::MAX - 1)));
    assert_eq!(table.push(&[]), Err(SourceError::Limit("row IDs")));
    assert_eq!(table.len(), 2);
    // A removed row still comes back under its own ID.
    let values = table.remove(RowId(u64::MAX - 1)).unwrap();
    table.restore(RowId(u64::MAX - 1), &values).unwrap();
    assert_eq!(table.row_ids(), &[RowId(u64::MAX - 2), RowId(u64::MAX - 1)]);
}

#[test]
fn a_restore_does_not_spend_an_id() {
    let mut table = table();
    let a = table.push(&[]).unwrap();
    table.remove(a).unwrap();
    table.restore(a, &[]).unwrap();
    assert_eq!(table.push(&[]), Ok(RowId(2)));
}
