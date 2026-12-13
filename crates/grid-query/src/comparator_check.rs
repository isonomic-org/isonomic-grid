// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A check that a registered comparator orders values consistently.

use std::cmp::Ordering;

use grid_core::{ColumnId, Comparator, SourceError, Table, Value};

use crate::keys::merge_sort;

/// Two values a comparator orders inconsistently.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ComparatorFault {
    /// The first value.
    pub a: Value,
    /// The second value.
    pub b: Value,
    /// What the comparator says of `a` against `b`.
    pub a_to_b: Ordering,
    /// What it says of `b` against `a`.
    pub b_to_a: Ordering,
}

/// Looks for values a comparator does not order as a total order
/// does: a value it calls unequal to itself; two it orders the same
/// way both ways round; or, once the values are sorted with it, a
/// value it puts after one sorted later, compared at distances 1, 2,
/// 4 and so on. It finds such faults as show in the order it gives; a
/// cycle among values it never compares may go unseen. Nulls and
/// not-a-number are left out, as sorting leaves them out. The sort
/// still gives one order whatever the comparator does; this is a
/// check for the comparator's author, not a step of sorting.
pub fn comparator_faults(values: &[Value], comparator: Comparator) -> Option<ComparatorFault> {
    let fault = |a: &Value, b: &Value| ComparatorFault {
        a: a.clone(),
        b: b.clone(),
        a_to_b: comparator(a, b),
        b_to_a: comparator(b, a),
    };
    let mut order: Vec<usize> = (0..values.len()).filter(|at| values[*at].class() == 0).collect();
    for at in &order {
        if comparator(&values[*at], &values[*at]).is_ne() {
            return Some(fault(&values[*at], &values[*at]));
        }
    }
    merge_sort(&mut order, |a, b| comparator(&values[a], &values[b]));
    let mut step = 1usize;
    while step < order.len() {
        for pair in order.windows(step + 1) {
            let (a, b) = (&values[pair[0]], &values[pair[step]]);
            let (there, back) = (comparator(a, b), comparator(b, a));
            if there.is_gt() || there != back.reverse() {
                return Some(fault(a, b));
            }
        }
        step = step.saturating_mul(2);
    }
    None
}

/// [`comparator_faults`] over the distinct values of a table's column,
/// under the comparator the column names; `Ok(None)` when it names
/// none or the comparator is consistent on these values.
pub fn column_comparator_faults(
    table: &Table,
    column: &ColumnId,
) -> Result<Option<ComparatorFault>, SourceError> {
    let index = table.column_index(column).ok_or(SourceError::UnknownColumn)?;
    let Some((spec, data)) = table.column(index) else { return Err(SourceError::UnknownColumn) };
    let Some(name) = spec.comparator.as_deref() else { return Ok(None) };
    let comparator = table
        .comparators()
        .get(name)
        .ok_or(SourceError::Unsupported("sorting with a comparator the table does not know"))?;
    let mut values: Vec<Value> = Vec::new();
    match data {
        grid_core::Column::Text(text) => {
            values.extend(text.dictionary().iter().cloned().map(Value::Text));
        }
        _ => values.extend((0..table.len()).map(|row| data.get(spec.ty, row))),
    }
    Ok(comparator_faults(&values, comparator))
}
