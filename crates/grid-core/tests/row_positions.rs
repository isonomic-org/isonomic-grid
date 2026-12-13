// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Finding rows by ID through removals, rows put back out of order and
//! batches that move rows.

use grid_core::{ColumnSpec, ColumnType, Edit, RowId, Table, Value};

fn table(rows: i64) -> (Table, Vec<RowId>) {
    let mut table = Table::new(vec![
        ColumnSpec::new("n", "N", ColumnType::Int),
        ColumnSpec::new("t", "T", ColumnType::Text),
    ]);
    let ids = (0..rows)
        .map(|i| table.push(&[Value::Int(i), Value::text(&format!("r{i}"))]).unwrap())
        .collect();
    (table, ids)
}

fn agrees(table: &Table) {
    for (at, id) in table.row_ids().iter().enumerate() {
        assert_eq!(table.row_of(*id), Some(at));
    }
}

#[test]
fn every_other_row_removed_one_at_a_time() {
    let (mut table, ids) = table(1_000);
    for id in ids.iter().step_by(2) {
        table.remove(*id).unwrap();
    }
    assert_eq!(table.len(), 500);
    for (i, id) in ids.iter().enumerate() {
        match table.row_of(*id) {
            Some(at) => {
                assert_eq!(i % 2, 1);
                assert_eq!(table.get(at, 0), Value::Int(i as i64));
                assert_eq!(table.get(at, 1), Value::text(&format!("r{i}")));
            }
            None => assert_eq!(i % 2, 0),
        }
    }
    agrees(&table);
}

#[test]
fn rows_put_back_and_moved_are_still_found() {
    let (mut table, ids) = table(100);
    let values = table.remove(ids[10]).unwrap();
    table.remove(ids[20]).unwrap();
    // Put back at the end, out of ID order.
    table.restore(ids[10], &values).unwrap();
    assert_eq!(table.row_of(ids[10]), Some(98));
    assert_eq!(table.restore(ids[10], &values), Err(grid_core::SourceError::Conflict));
    agrees(&table);
    table.remove(ids[50]).unwrap();
    agrees(&table);
    let fresh = table.push(&[Value::Int(-1)]).unwrap();
    assert_eq!(table.row_of(fresh), Some(table.len() - 1));
    agrees(&table);
    // A batch that puts rows back in ID order again.
    table.restructure(&[Edit::MoveRow { row: ids[10], before: Some(ids[11]) }]).unwrap();
    agrees(&table);
    assert_eq!(table.row_of(ids[10]), Some(10));
    table.restructure(&[Edit::MoveRow { row: ids[0], before: None }]).unwrap();
    agrees(&table);
    assert_eq!(table.row_of(ids[0]), Some(table.len() - 1));
    assert_eq!(table.row_of(ids[20]), None);
    assert_eq!(table.row_of(RowId(1 << 40)), None);
}

#[test]
fn many_single_removals_stay_cheap() {
    let (mut table, ids) = table(200_000);
    for id in ids.iter().step_by(10) {
        table.remove(*id).unwrap();
    }
    assert_eq!(table.len(), 180_000);
    assert_eq!(table.get(0, 0), Value::Int(1));
    agrees(&table);
}
