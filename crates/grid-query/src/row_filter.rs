// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A filter asked of one row at a time, for work that only looks at a
//! few rows, such as styling the rows in view. It keeps the rows
//! [`crate::matching`] keeps, with the same refusals; only a
//! registered filter's test that panics differs: here it fails that
//! row, where `matching` refuses the whole query.

use std::cmp::Ordering;
use std::collections::HashSet;

use grid_core::limits::{MAX_FILTER_DEPTH, MAX_FILTER_TEXT_BYTES};
use grid_core::{
    Column, ColumnType, Compare, Filter, Functions, SourceError, Table, Value, compare,
    compare_whole_float, fold, natural_cmp,
};

use crate::text_test::{TextTest, is_text_test};

type Test<'a> = Box<dyn Fn(usize) -> bool + 'a>;

/// A filter made ready to ask of single rows of one table.
///
/// ```
/// use grid_core::{ColumnId, ColumnSpec, ColumnType, Compare, Filter, Table, Value};
/// use grid_query::RowFilter;
///
/// let mut table = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
/// for n in [50, 150] {
///     table.push(&[Value::Int(n)]).unwrap();
/// }
/// table.push(&[Value::Null]).unwrap();
/// let big = Filter::Is { column: ColumnId::new("n"), compare: Compare::Gt, value: Value::Int(100) };
/// let test = RowFilter::new(&table, &big).unwrap();
/// assert_eq!((0..3).map(|row| test.matches(row)).collect::<Vec<_>>(), [false, true, false]);
/// ```
pub struct RowFilter<'a> {
    test: Test<'a>,
    len: usize,
}

impl<'a> RowFilter<'a> {
    /// Readies `filter` for `table`, refusing what [`crate::matching`]
    /// refuses: a filter nested deeper than `MAX_FILTER_DEPTH`, a column
    /// the table lacks, a comparison or registered filter it does not
    /// know, a text past `MAX_FILTER_TEXT_BYTES`.
    pub fn new(table: &'a Table, filter: &Filter) -> Result<Self, SourceError> {
        if filter.deeper_than(MAX_FILTER_DEPTH) {
            return Err(SourceError::Limit("filter depth"));
        }
        Ok(Self { test: ready(table, filter)?, len: table.len() })
    }

    /// Whether the row at a table position passes; a position past the
    /// end passes nothing.
    pub fn matches(&self, row: usize) -> bool {
        row < self.len && (self.test)(row)
    }
}

fn ready<'a>(table: &'a Table, filter: &Filter) -> Result<Test<'a>, SourceError> {
    let index = |id| table.column_index(id).ok_or(SourceError::UnknownColumn);
    Ok(match filter {
        Filter::All(parts) => {
            let parts =
                parts.iter().map(|part| ready(table, part)).collect::<Result<Vec<_>, _>>()?;
            Box::new(move |row| parts.iter().all(|part| part(row)))
        }
        Filter::Any(parts) => {
            let parts =
                parts.iter().map(|part| ready(table, part)).collect::<Result<Vec<_>, _>>()?;
            Box::new(move |row| parts.iter().any(|part| part(row)))
        }
        Filter::Not(inner) => {
            let inner = ready(table, inner)?;
            Box::new(move |row| !inner(row))
        }
        Filter::Is { column, compare, value } => {
            if !crate::filter::known(*compare) {
                return Err(SourceError::Unsupported("this comparison"));
            }
            if let Value::Text(needle) = value
                && is_text_test(*compare)
                && needle.len() > MAX_FILTER_TEXT_BYTES
            {
                return Err(SourceError::Limit("filter text"));
            }
            leaf(table, index(column)?, *compare, value.clone())
        }
        Filter::OneOf { column, values } => {
            let at = index(column)?;
            let tests: Vec<_> = (values.iter().filter(|value| !value.is_null()))
                .map(|value| leaf(table, at, Compare::Eq, value.clone()))
                .collect();
            Box::new(move |row| tests.iter().any(|test| test(row)))
        }
        Filter::IsNull { column } => {
            let at = index(column)?;
            let (_, data) = table.column(at).ok_or(SourceError::UnknownColumn)?;
            Box::new(move |row| data.is_null(row))
        }
        Filter::Rows { ids } => {
            let keep: HashSet<usize> = ids.iter().filter_map(|id| table.row_of(*id)).collect();
            Box::new(move |row| keep.contains(&row))
        }
        Filter::Named { column, name, params } => {
            let at = index(column)?;
            let ty = table.specs()[at].ty;
            let entry = table.functions().check_filter(name, ty, params)?;
            match (Functions::expand(entry, column, params), entry.test()) {
                (Some(inner), _) => ready(table, &inner)?,
                (None, Some(test)) => {
                    let (spec, data) = table.column(at).ok_or(SourceError::UnknownColumn)?;
                    let params = params.clone();
                    Box::new(move |row| {
                        let cell = data.get(spec.ty, row);
                        let run = || test(&cell, &params);
                        !cell.is_null()
                            && std::panic::catch_unwind(std::panic::AssertUnwindSafe(run))
                                .unwrap_or(false)
                    })
                }
                (None, None) => return Err(SourceError::Unsupported("this filter")),
            }
        }
        _ => return Err(SourceError::Unsupported("this filter")),
    })
}

/// Whether an ordering passes a comparison, as `matching` decides.
fn holds(ordering: Ordering, test: Compare) -> bool {
    match test {
        Compare::Eq => ordering == Ordering::Equal,
        Compare::Ne => ordering != Ordering::Equal,
        Compare::Lt => ordering == Ordering::Less,
        Compare::Le => ordering != Ordering::Greater,
        Compare::Gt => ordering == Ordering::Greater,
        Compare::Ge => ordering != Ordering::Less,
        _ => false,
    }
}

/// Floats in the order every executor shares.
fn total(cell: f64, wanted: f64) -> Ordering {
    match (cell.is_nan(), wanted.is_nan()) {
        (false, false) => cell.partial_cmp(&wanted).unwrap_or(Ordering::Equal),
        (nan, other) => nan.cmp(&other),
    }
}

/// One comparison of a column, a row at a time, by the same cases as
/// the executor's.
fn leaf<'a>(table: &'a Table, index: usize, test: Compare, value: Value) -> Test<'a> {
    let Some((spec, column)) = table.column(index) else { return Box::new(|_| false) };
    if value.is_null() {
        return Box::new(|_| false);
    }
    let textual = is_text_test(test);
    let unsigned = spec.ty == ColumnType::Ref;
    let int = move |data: &[i64], row: usize| match unsigned {
        true => i128::from(data[row] as u64),
        false => i128::from(data[row]),
    };
    match (column, &value) {
        (Column::Int(data, valid), Value::Int(_) | Value::Date(_) | Value::DateTime(_))
        | (Column::Int(data, valid), Value::Duration(_) | Value::Choice(_) | Value::Ref(_))
            if !textual =>
        {
            let wanted = match value {
                Value::Int(v) | Value::DateTime(v) | Value::Duration(v) => i128::from(v),
                Value::Date(v) => i128::from(v),
                Value::Choice(v) => i128::from(v),
                Value::Ref(v) => i128::from(v),
                _ => 0,
            };
            Box::new(move |row| valid[row] && holds(int(data, row).cmp(&wanted), test))
        }
        (Column::Int(data, valid), Value::Float(wanted)) if !textual => {
            let wanted = *wanted;
            Box::new(move |row| {
                valid[row] && holds(compare_whole_float(int(data, row), wanted), test)
            })
        }
        (Column::Int(data, valid), Value::Text(wanted))
            if textual && spec.ty == ColumnType::Choice =>
        {
            let Some(tested) = TextTest::new(test, wanted) else { return Box::new(|_| false) };
            Box::new(move |row| {
                let label = usize::try_from(data[row]).ok().and_then(|at| spec.choices.get(at));
                valid[row] && label.is_some_and(|label| tested.hits(label))
            })
        }
        (Column::Float(data, valid), _) if !textual && value.as_whole().is_some() => {
            let wanted = value.as_whole().unwrap_or(0);
            Box::new(move |row| {
                valid[row] && holds(compare_whole_float(wanted, data[row]).reverse(), test)
            })
        }
        (Column::Float(data, valid), _) if !textual && value.as_f64().is_some() => {
            let wanted = value.as_f64().unwrap_or(f64::NAN);
            Box::new(move |row| valid[row] && holds(total(data[row], wanted), test))
        }
        (Column::Text(text), Value::Text(wanted)) if textual => {
            let Some(tested) = TextTest::new(test, wanted) else { return Box::new(|_| false) };
            Box::new(move |row| text.validity()[row] && tested.hits(text.get(row)))
        }
        (Column::Text(text), Value::Text(wanted)) if matches!(test, Compare::Eq | Compare::Ne) => {
            let (equal, code) = (test == Compare::Eq, text.code_of(wanted));
            Box::new(move |row| text.validity()[row] && (Some(text.codes()[row]) == code) == equal)
        }
        (Column::Text(text), Value::Text(wanted)) => {
            // Ordered as the column sorts: by the dictionary's ranks when
            // the text is in it, and otherwise as the executor places it.
            let natural = spec.natural_order;
            let ranks = text.ranks_in(natural);
            let wanted: std::sync::Arc<str> = wanted.clone();
            let placed = text.code_of(&wanted).map(|code| ranks[code as usize]);
            let folded = fold(&wanted);
            Box::new(move |row| {
                if !text.validity()[row] {
                    return false;
                }
                let ordering = match placed {
                    Some(rank) => ranks[text.codes()[row] as usize].cmp(&rank),
                    None => {
                        let entry: &str = text.get(row);
                        let less = match natural {
                            true => natural_cmp(entry, &wanted).is_lt(),
                            false => (fold(entry).as_str(), entry) < (folded.as_str(), &*wanted),
                        };
                        if less { Ordering::Less } else { Ordering::Greater }
                    }
                };
                holds(ordering, test)
            })
        }
        _ if value.as_f64().is_none() && !spec.ty.accepts(&value) => Box::new(|_| false),
        _ => {
            let numeric = value.as_f64().is_some();
            Box::new(move |row| {
                let cell = column.get(spec.ty, row);
                if cell.is_null() || cell.as_f64().is_some() != numeric || textual {
                    return false;
                }
                holds(compare(&cell, &value), test)
            })
        }
    }
}
