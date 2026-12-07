// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tables and helpers shared by the filter tests.

#![allow(dead_code)]

use grid_core::*;
use grid_query::*;

/// Row counts on both sides of a bitmap word.
pub const SIZES: [usize; 10] = [0, 1, 2, 63, 64, 65, 127, 128, 129, 200];

pub fn col(name: &str) -> ColumnId {
    ColumnId::new(name)
}

pub fn is(column: &str, compare: Compare, value: Value) -> Filter {
    Filter::Is { column: col(column), compare, value }
}

pub fn not(filter: Filter) -> Filter {
    Filter::Not(Box::new(filter))
}

pub fn n_is_null(row: usize) -> bool {
    row % 7 == 3
}

pub fn tag_of(row: usize) -> Option<&'static str> {
    match row % 5 {
        0 => None,
        1 => Some(""),
        2 => Some("Odd"),
        3 => Some("éven"),
        _ => Some("odd"),
    }
}

/// `n` is the row number (null every seventh row), `tag` cycles
/// through null, empty and three strings, `x` is half the row number.
pub fn numbered(rows: usize) -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("n", "N", ColumnType::Int),
        ColumnSpec::new("tag", "Tag", ColumnType::Text),
        ColumnSpec::new("x", "X", ColumnType::Float),
    ]);
    for row in 0..rows {
        let n = if n_is_null(row) { Value::Null } else { Value::Int(row as i64) };
        let tag = tag_of(row).map_or(Value::Null, Value::text);
        table.push(&[n, tag, Value::Float(row as f64 / 2.0)]).unwrap();
    }
    table
}

pub fn rows_where(len: usize, test: impl Fn(usize) -> bool) -> Vec<u32> {
    (0..len).filter(|row| test(*row)).map(|row| row as u32).collect()
}

pub fn hits(table: &Table, filter: &Filter) -> Vec<u32> {
    let bitmap = matching(table, filter).unwrap();
    assert_eq!(bitmap.len(), table.len(), "one bit per row: {filter:?}");
    let ones = bitmap.ones();
    assert_eq!(bitmap.count(), ones.len(), "count agrees with ones: {filter:?}");
    assert!(ones.iter().all(|row| (*row as usize) < table.len()), "no bit past the end");
    assert!(!bitmap.get(table.len()), "the bit past the end reads false");
    ones
}
