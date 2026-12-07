// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_core::{AggregateFn, Column, ColumnType, Decimal, Table, Value, compare};

/// The exact sum of decimals, at the finest scale among them. `None`
/// when it does not fit, and the caller falls back to a float; null
/// when there is nothing to add.
fn decimal_sum(values: impl Iterator<Item = Decimal>) -> Option<Value> {
    let mut sum: Option<Decimal> = None;
    for value in values {
        let Some(so_far) = sum else {
            sum = Some(value);
            continue;
        };
        let scale = so_far.scale.max(value.scale);
        let raise = |d: Decimal| {
            (d.scale..scale).try_fold(d.mantissa, |mantissa, _| mantissa.checked_mul(10))
        };
        sum = Some(Decimal { mantissa: raise(so_far)?.checked_add(raise(value)?)?, scale });
    }
    Some(sum.map_or(Value::Null, Value::Decimal))
}

/// One aggregate over the given rows of one column. Nulls are
/// skipped; so is not-a-number, except by the distinct count, where
/// it is one value. A sum of decimals is exact while it fits. An
/// aggregate over no values is null, except the counts.
pub fn aggregate(table: &Table, index: usize, function: AggregateFn, rows: &[u32]) -> Value {
    if function == AggregateFn::Count {
        return Value::Int(rows.len() as i64);
    }
    let Some((spec, column)) = table.column(index) else { return Value::Null };
    let present = |row: &&u32| !column.is_null(**row as usize);
    if function == AggregateFn::CountValues {
        return Value::Int(rows.iter().filter(present).count() as i64);
    }
    if function == AggregateFn::CountDistinct {
        let mut cells: Vec<Value> =
            rows.iter().filter(present).map(|row| column.get(spec.ty, *row as usize)).collect();
        cells.sort_by(compare);
        cells.dedup_by(|a, b| compare(a, b).is_eq());
        return Value::Int(cells.len() as i64);
    }
    if function == AggregateFn::Sum
        && spec.ty == ColumnType::Decimal
        && let Some(sum) = decimal_sum(rows.iter().filter(present).map(|row| {
            match column.get(spec.ty, *row as usize) {
                Value::Decimal(value) => value,
                _ => Decimal { mantissa: 0, scale: 0 },
            }
        }))
    {
        return sum;
    }
    if matches!(function, AggregateFn::Min | AggregateFn::Max) {
        let cells = rows.iter().filter(present).map(|row| column.get(spec.ty, *row as usize));
        let cells = cells.filter(|cell| cell.class() == 0);
        let best = if function == AggregateFn::Min {
            cells.min_by(compare)
        } else {
            cells.max_by(compare)
        };
        return best.unwrap_or(Value::Null);
    }
    // Sum and average. Integers stay integers until they overflow.
    let mut count = 0usize;
    let mut float = 0.0f64;
    let mut int: Option<i64> = Some(0);
    for row in rows.iter().filter(present) {
        let row = *row as usize;
        let value = match column {
            Column::Int(data, _) => {
                int = int.and_then(|sum| sum.checked_add(data[row]));
                data[row] as f64
            }
            Column::Float(data, _) if data[row].is_nan() => continue,
            Column::Float(data, _) => {
                int = None;
                data[row]
            }
            _ => {
                int = None;
                match column.get(spec.ty, row).as_f64() {
                    Some(value) if !value.is_nan() => value,
                    _ => continue,
                }
            }
        };
        float += value;
        count += 1;
    }
    match (function, count, int) {
        (_, 0, _) => Value::Null,
        (AggregateFn::Sum, _, Some(sum)) if spec.ty == ColumnType::Int => Value::Int(sum),
        (AggregateFn::Sum, ..) => Value::Float(float),
        _ => Value::Float(float / count as f64),
    }
}
