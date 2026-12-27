// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rollups: an aggregation over the rows named by ID, a missing one
//! passed over and one named twice counted once.

use grid_core::{AggregateFn, ColumnSpec, ColumnType, RowId, Table, Value};
use grid_query::rollup;

#[test]
fn a_rollup_aggregates_the_rows_named_once_each() {
    let mut table = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
    let ids: Vec<RowId> = [Value::Int(1), Value::Null, Value::Int(2)]
        .iter()
        .map(|v| table.push(std::slice::from_ref(v)).unwrap())
        .collect();
    assert_eq!(rollup(&table, 0, AggregateFn::Sum, &ids), Value::Int(3));
    assert_eq!(rollup(&table, 0, AggregateFn::CountValues, &ids), Value::Int(2));
    let twice = [ids[0], ids[0], RowId(999)];
    assert_eq!(rollup(&table, 0, AggregateFn::Count, &twice), Value::Int(1));
    assert_eq!(rollup(&table, 0, AggregateFn::Sum, &[]), Value::Null);
    assert_eq!(rollup(&table, 0, AggregateFn::Count, &[]), Value::Int(0));
}
