// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::ops::RangeInclusive;

use grid_core::{ColumnId, Decimal, SourceError, Table, Value, ViewQuery, compare};

use crate::aggregate::duration_totals;
use crate::{ViewResult, ViewRow};

/// What the status bar says about the selected cells.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Summary {
    /// Data cells selected; group rows are not counted.
    pub cells: usize,
    /// Of those, the cells that are not null.
    pub values: usize,
    /// Of those, the numbers: integers, decimals, durations and
    /// floats that are not not-a-number, as [`crate::aggregate`]
    /// sums them. The figures below are over these, and all four are
    /// null when durations are among them with other numbers, since a
    /// length of time and a plain number neither add nor compare.
    pub numbers: usize,
    /// Of plain numbers, exact while every one is an integer or a
    /// decimal and the sum fits, a float otherwise. Of durations, a
    /// duration, as the column's sum is. Null with no numbers.
    pub sum: Value,
    /// The mean of the numbers: a float of plain numbers, a duration
    /// of durations, as the column's average is. Null with none.
    pub average: Value,
    /// The smallest number; null with none.
    pub min: Value,
    /// The largest number; null with none.
    pub max: Value,
}

impl Default for Summary {
    fn default() -> Self {
        Self {
            cells: 0,
            values: 0,
            numbers: 0,
            sum: Value::Null,
            average: Value::Null,
            min: Value::Null,
            max: Value::Null,
        }
    }
}

/// A rectangle of the view: rows of the flattened result and
/// positions among the given columns, both ends included.
pub type Block = (RangeInclusive<usize>, RangeInclusive<usize>);

/// Merges overlapping or touching row spans.
fn union(mut spans: Vec<(usize, usize)>) -> Vec<(usize, usize)> {
    spans.sort_unstable();
    let mut out: Vec<(usize, usize)> = Vec::with_capacity(spans.len());
    for (start, end) in spans {
        match out.last_mut() {
            Some(last) if start <= last.1.saturating_add(1) => last.1 = last.1.max(end),
            _ => out.push((start, end)),
        }
    }
    out
}

/// Counts and figures over the cells of some blocks of the view. A
/// cell in two blocks counts once; a block past the view's edge is
/// cut to it.
pub fn summarize(
    table: &Table,
    rows: &[ViewRow],
    columns: &[ColumnId],
    blocks: &[Block],
) -> Result<Summary, SourceError> {
    let mut summary = Summary::default();
    let (mut float, mut exact) = (0.0f64, Some(Decimal { mantissa: 0, scale: 0 }));
    let mut decimals = false;
    // Durations are added apart, exactly, in microseconds.
    let (mut micros, mut durations) = (0i128, 0usize);
    for (at, id) in columns.iter().enumerate() {
        let spans: Vec<(usize, usize)> = blocks
            .iter()
            .filter(|(_, across)| across.contains(&at))
            .filter(|(down, _)| down.start() <= down.end() && *down.start() < rows.len())
            .map(|(down, _)| (*down.start(), (*down.end()).min(rows.len().saturating_sub(1))))
            .collect();
        if spans.is_empty() {
            continue;
        }
        let index = table.column_index(id).ok_or(SourceError::UnknownColumn)?;
        for (start, end) in union(spans) {
            for view_row in &rows[start..=end] {
                let ViewRow::Data { row, .. } = view_row else { continue };
                summary.cells += 1;
                let value = table.get(*row as usize, index);
                if value.is_null() {
                    continue;
                }
                summary.values += 1;
                let as_decimal = match &value {
                    Value::Int(n) => Some(Decimal { mantissa: i128::from(*n), scale: 0 }),
                    Value::Decimal(d) => {
                        decimals = true;
                        Some(*d)
                    }
                    Value::Float(x) if !x.is_nan() => None,
                    Value::Duration(v) => {
                        micros += i128::from(*v);
                        durations += 1;
                        None
                    }
                    _ => continue,
                };
                summary.numbers += 1;
                float += value.as_f64().unwrap_or(0.0);
                exact = match (exact, as_decimal) {
                    (Some(sum), Some(add)) => add_exact(sum, add),
                    _ => None,
                };
                if summary.min.is_null() || compare(&value, &summary.min).is_lt() {
                    summary.min = value.clone();
                }
                if summary.max.is_null() || compare(&value, &summary.max).is_gt() {
                    summary.max = value;
                }
            }
        }
    }
    if durations > 0 {
        // Durations alone total as durations; with other numbers
        // there is no total and no least or greatest.
        (summary.sum, summary.average) = duration_totals(micros, durations);
        if durations < summary.numbers {
            summary.sum = Value::Null;
            summary.average = Value::Null;
            summary.min = Value::Null;
            summary.max = Value::Null;
        }
    } else if summary.numbers > 0 {
        summary.sum = match exact {
            Some(sum) if !decimals => {
                i64::try_from(sum.mantissa).map_or(Value::Decimal(sum), Value::Int)
            }
            Some(sum) => Value::Decimal(sum),
            None => Value::Float(float),
        };
        summary.average = Value::Float(float / summary.numbers as f64);
    }
    Ok(summary)
}

fn add_exact(a: Decimal, b: Decimal) -> Option<Decimal> {
    let scale = a.scale.max(b.scale);
    let raise = |d: Decimal| (d.scale..scale).try_fold(d.mantissa, |m, _| m.checked_mul(10));
    Some(Decimal { mantissa: raise(a)?.checked_add(raise(b)?)?, scale })
}

/// What the status bar says about the rows.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct RowStatus {
    /// Rows in the table.
    pub total: usize,
    /// Rows the filter and the search keep.
    pub matched: usize,
    /// Whether a filter or a search narrows the rows.
    pub filtered: bool,
    /// The columns the filter tests, in the order they first appear.
    pub filtered_columns: Vec<ColumnId>,
}

/// The row counts and filter state of a query's result.
pub fn row_status(table: &Table, query: &ViewQuery, result: &ViewResult) -> RowStatus {
    let mut filtered_columns = Vec::new();
    if let Some(filter) = &query.filter {
        filter.columns(&mut filtered_columns);
    }
    RowStatus {
        total: table.len(),
        matched: result.matched,
        filtered: query.filter.is_some() || !query.search.trim().is_empty(),
        filtered_columns,
    }
}
