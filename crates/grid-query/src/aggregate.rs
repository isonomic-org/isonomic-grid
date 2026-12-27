// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_core::{
    AggregateFn, Column, ColumnId, ColumnType, Decimal, SourceError, Table, Value, compare,
};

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

/// The sum and the mean of durations, given as the exact sum of their
/// microseconds and how many there are; both are durations. The sum
/// is a float of microseconds only past the range of a duration. The
/// mean lies between the least and the greatest, so it always fits;
/// it is rounded to the microsecond, half away from zero. Both are
/// null with no durations.
pub(crate) fn duration_totals(sum: i128, count: usize) -> (Value, Value) {
    if count == 0 {
        return (Value::Null, Value::Null);
    }
    let total = i64::try_from(sum).map_or(Value::Float(sum as f64), Value::Duration);
    let count = count as i128;
    let (whole, rest) = (sum / count, sum % count);
    let mean = whole + if rest.abs() * 2 >= count { sum.signum() } else { 0 };
    (total, i64::try_from(mean).map_or(Value::Null, Value::Duration))
}

/// The number of distinct non-null values among the rows. Text is
/// counted by dictionary code, never by comparing strings; every
/// not-a-number counts as one value, and zero as one whatever its sign.
fn distinct(ty: ColumnType, column: &Column, rows: &[u32]) -> usize {
    let present = rows.iter().map(|row| *row as usize).filter(|row| !column.is_null(*row));
    match column {
        Column::Text(text) => {
            let mut seen = vec![false; text.dictionary().len()];
            let codes = text.codes();
            present.filter(|row| !std::mem::replace(&mut seen[codes[*row] as usize], true)).count()
        }
        Column::Int(data, _) => {
            let mut cells: Vec<i64> = present.map(|row| data[row]).collect();
            cells.sort_unstable();
            cells.dedup();
            cells.len()
        }
        Column::Float(data, _) => {
            let cells: Vec<f64> = present.map(|row| data[row]).collect();
            let nan = cells.iter().any(|cell| cell.is_nan());
            let mut cells: Vec<f64> = cells.into_iter().filter(|cell| !cell.is_nan()).collect();
            cells.sort_unstable_by(f64::total_cmp);
            cells.dedup_by(|a, b| a == b);
            cells.len() + usize::from(nan)
        }
        Column::Bool(data, _) => {
            let mut seen = [false; 2];
            present
                .filter(|row| !std::mem::replace(&mut seen[usize::from(data[*row])], true))
                .count()
        }
        Column::Other(_) => {
            let mut cells: Vec<Value> = present.map(|row| column.get(ty, row)).collect();
            cells.sort_by(compare);
            cells.dedup_by(|a, b| compare(a, b).is_eq());
            cells.len()
        }
    }
}

/// Whether this version works out an aggregate function.
pub(crate) fn known(function: AggregateFn) -> bool {
    matches!(
        function,
        AggregateFn::Count
            | AggregateFn::CountValues
            | AggregateFn::CountDistinct
            | AggregateFn::Sum
            | AggregateFn::Average
            | AggregateFn::Min
            | AggregateFn::Max
    )
}

/// Refuses any aggregate function this version does not know.
pub(crate) fn refuse_unknown<'a>(
    mut functions: impl Iterator<Item = &'a AggregateFn>,
) -> Result<(), SourceError> {
    if functions.all(|function| known(*function)) {
        Ok(())
    } else {
        Err(SourceError::Unsupported("this aggregate"))
    }
}

/// Refuses an aggregate the table cannot work out: a function this
/// version does not know, or a named one the table has not registered
/// or that does not work over its column's type. A column the table
/// does not have is left to the run to refuse.
pub(crate) fn refuse_unknown_in<'a>(
    table: &Table,
    mut aggregates: impl Iterator<Item = (&'a ColumnId, &'a AggregateFn)>,
) -> Result<(), SourceError> {
    aggregates.try_for_each(|(column, function)| match function {
        AggregateFn::Named(name) => {
            let Some(at) = table.column_index(column) else { return Ok(()) };
            let ty = table.specs()[at].ty;
            table.functions().check_aggregation(name.as_str(), ty).map(drop)
        }
        other => refuse_unknown(std::iter::once(other)),
    })
}

/// A named aggregation: a built-in works out as its function does; an
/// app's is given the non-null cells that are not not-a-number, in row
/// order. Null when the name is not registered or the function panics.
fn named(table: &Table, index: usize, name: grid_core::FunctionName, rows: &[u32]) -> Value {
    let Some(entry) = table.functions().aggregation(name.as_str()) else { return Value::Null };
    if let Some(function) = entry.builtin() {
        return aggregate(table, index, function, rows);
    }
    let (Some(run), Some((spec, column))) = (entry.run(), table.column(index)) else {
        return Value::Null;
    };
    if !entry.applies(spec.ty) {
        return Value::Null;
    }
    let cells: Vec<Value> = (rows.iter())
        .map(|row| column.get(spec.ty, *row as usize))
        .filter(|cell| cell.class() == 0)
        .collect();
    std::panic::catch_unwind(|| run(&cells)).unwrap_or(Value::Null)
}

/// One aggregate over the given rows of one column. Nulls are
/// skipped; so is not-a-number, except by the distinct count, where
/// it is one value. A sum of decimals is exact while it fits. Sum and
/// average are of numbers (integers, floats, decimals and durations)
/// only, and null for any other type. Of durations both are
/// durations: the sum is exact (a float of microseconds only past the
/// range of a duration) and the average is rounded to the microsecond,
/// half away from zero. An aggregate over no values is null, except
/// the counts.
pub fn aggregate(table: &Table, index: usize, function: AggregateFn, rows: &[u32]) -> Value {
    if let AggregateFn::Named(name) = function {
        return named(table, index, name, rows);
    }
    // The runs refuse an unknown function first (`known`); here, with
    // no error to give, it has no figure.
    if !known(function) {
        return Value::Null;
    }
    if function == AggregateFn::Count {
        return Value::Int(rows.len() as i64);
    }
    let Some((spec, column)) = table.column(index) else { return Value::Null };
    let present = |row: &&u32| !column.is_null(**row as usize);
    if function == AggregateFn::CountValues {
        return Value::Int(rows.iter().filter(present).count() as i64);
    }
    if function == AggregateFn::CountDistinct {
        return Value::Int(distinct(spec.ty, column, rows) as i64);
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
    // Sum and average are of quantities only: of choices, dates,
    // date-times, booleans, text and the rest they are null.
    if !spec.ty.is_numeric() {
        return Value::Null;
    }
    if spec.ty == ColumnType::Duration {
        let (mut sum, mut count) = (0i128, 0usize);
        for row in rows.iter().filter(present) {
            if let Value::Duration(micros) = column.get(spec.ty, *row as usize) {
                sum += i128::from(micros);
                count += 1;
            }
        }
        let (sum, average) = duration_totals(sum, count);
        return if function == AggregateFn::Sum { sum } else { average };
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

/// A rollup: `function` over column `index` of the rows of `table`
/// with these IDs, by the same rules as [`aggregate`]. An ID the
/// table does not hold is passed over, so a deleted or never-made row
/// counts for nothing; a row named twice counts once. Over no rows,
/// a count is 0 and the rest are null.
pub fn rollup(
    table: &Table,
    index: usize,
    function: AggregateFn,
    ids: &[grid_core::RowId],
) -> Value {
    let mut rows: Vec<u32> = ids
        .iter()
        .filter_map(|id| table.row_of(*id))
        .filter_map(|at| u32::try_from(at).ok())
        .collect();
    rows.sort_unstable();
    rows.dedup();
    aggregate(table, index, function, &rows)
}

#[cfg(test)]
mod known_tests {
    use super::*;

    #[test]
    fn every_aggregate_of_this_version_is_known() {
        use AggregateFn as A;
        let all = [A::Count, A::CountValues, A::CountDistinct, A::Sum, A::Average, A::Min, A::Max];
        for function in all {
            assert!(known(function), "{function:?}");
        }
        assert!(refuse_unknown(all.iter()).is_ok());
    }
}
