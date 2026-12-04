// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_core::{Column, Table, Value};

/// What a status bar shows about the selected cells.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Summary {
    /// Cells selected, empty ones included.
    pub cells: usize,
    /// Cells that are not null.
    pub values: usize,
    /// Cells holding a number, not-a-number aside, in numeric columns.
    pub numbers: usize,
    /// Exact for integers while the sum fits; a float otherwise. Null
    /// when there are no numbers, as are the three below.
    pub sum: Value,
    pub average: Value,
    pub min: Value,
    pub max: Value,
}

/// Summarises cells given as (table row, column index). Cells out of
/// range count as empty.
pub fn summarize(table: &Table, cells: impl IntoIterator<Item = (u32, usize)>) -> Summary {
    let mut summary = Summary::default();
    let mut int: Option<i64> = Some(0);
    let mut float = 0.0f64;
    let (mut min, mut max) = (f64::INFINITY, f64::NEG_INFINITY);
    let (mut min_value, mut max_value) = (Value::Null, Value::Null);
    for (row, column) in cells {
        summary.cells += 1;
        let Some((spec, data)) = table.column(column) else { continue };
        let row = row as usize;
        if row >= data.len() || data.is_null(row) {
            continue;
        }
        summary.values += 1;
        if !spec.ty.is_numeric() {
            continue;
        }
        let cell = data.get(spec.ty, row);
        let Some(number) = cell.as_f64().filter(|n| !n.is_nan()) else { continue };
        summary.numbers += 1;
        int = match (int, data) {
            (Some(sum), Column::Int(values, _)) if spec.ty == grid_core::ColumnType::Int => {
                sum.checked_add(values[row])
            }
            _ => None,
        };
        float += number;
        if number < min {
            (min, min_value) = (number, cell.clone());
        }
        if number > max {
            (max, max_value) = (number, cell);
        }
    }
    if summary.numbers > 0 {
        summary.sum = int.map_or(Value::Float(float), Value::Int);
        summary.average = Value::Float(float / summary.numbers as f64);
        summary.min = min_value;
        summary.max = max_value;
    }
    summary
}
