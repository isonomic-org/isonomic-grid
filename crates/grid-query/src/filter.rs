// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::cmp::Ordering;
use std::collections::HashSet;

use grid_core::{
    Column, ColumnId, ColumnType, Compare, Filter, FilterTest, Functions, SourceError, Table,
    Value, compare, compare_whole_float, fold,
};

use grid_core::limits::{MAX_FILTER_DEPTH, MAX_FILTER_TEXT_BYTES};

use crate::Bitmap;

fn holds(ordering: Ordering, test: Compare) -> bool {
    match test {
        Compare::Eq => ordering == Ordering::Equal,
        Compare::Ne => ordering != Ordering::Equal,
        Compare::Lt => ordering == Ordering::Less,
        Compare::Le => ordering != Ordering::Greater,
        Compare::Gt => ordering == Ordering::Greater,
        Compare::Ge => ordering != Ordering::Less,
        // Refused by `walk` before any cell is read.
        _ => false,
    }
}

/// Two floats in the order every executor shares: not-a-number
/// equals itself and lies above every number; the two zeros are equal.
fn total(cell: f64, wanted: f64) -> Ordering {
    match (cell.is_nan(), wanted.is_nan()) {
        (false, false) => cell.partial_cmp(&wanted).unwrap_or(Ordering::Equal),
        (nan, other) => nan.cmp(&other),
    }
}

/// Whether `hay` contains (or starts with) an already folded needle.
/// Plain ASCII text is matched in place, with no allocation.
pub(crate) fn text_matches(hay: &str, needle: &str, prefix: bool) -> bool {
    if needle.is_empty() {
        return true;
    }
    if !hay.is_ascii() || !needle.is_ascii() {
        let folded = fold(hay);
        return if prefix { folded.starts_with(needle) } else { folded.contains(needle) };
    }
    let (hay, needle) = (hay.as_bytes(), needle.as_bytes());
    if prefix {
        return hay.len() >= needle.len() && hay[..needle.len()].eq_ignore_ascii_case(needle);
    }
    hay.windows(needle.len()).any(|window| window.eq_ignore_ascii_case(needle))
}

fn column_of(table: &Table, id: &ColumnId) -> Result<usize, SourceError> {
    table.column_index(id).ok_or(SourceError::UnknownColumn)
}

fn leaf(table: &Table, index: usize, test: Compare, value: &Value) -> Bitmap {
    let len = table.len();
    let Some((spec, column)) = table.column(index) else { return Bitmap::new(len, false) };
    if value.is_null() {
        return Bitmap::new(len, false);
    }
    let textual = crate::text_test::is_text_test(test);
    match (column, value) {
        (Column::Int(data, valid), Value::Int(_) | Value::Date(_) | Value::DateTime(_))
        | (Column::Int(data, valid), Value::Duration(_) | Value::Choice(_) | Value::Ref(_))
            if !textual =>
        {
            // Compared in 128 bits: references, on either side, are
            // unsigned; every other number keeps its sign.
            let wanted = match value {
                Value::Int(v) | Value::DateTime(v) | Value::Duration(v) => i128::from(*v),
                Value::Date(v) => i128::from(*v),
                Value::Choice(v) => i128::from(*v),
                Value::Ref(v) => i128::from(*v),
                _ => 0,
            };
            let unsigned = spec.ty == ColumnType::Ref;
            Bitmap::from_fn(len, |row| {
                let cell =
                    if unsigned { i128::from(data[row] as u64) } else { i128::from(data[row]) };
                valid[row] && holds(cell.cmp(&wanted), test)
            })
        }
        (Column::Int(data, valid), Value::Float(wanted)) if !textual => {
            // Exact: neither side is rounded to the other's type.
            let unsigned = spec.ty == ColumnType::Ref;
            Bitmap::from_fn(len, |row| {
                let cell =
                    if unsigned { i128::from(data[row] as u64) } else { i128::from(data[row]) };
                valid[row] && holds(compare_whole_float(cell, *wanted), test)
            })
        }
        (Column::Int(data, valid), Value::Text(wanted))
            if textual && spec.ty == ColumnType::Choice =>
        {
            // A text test on choices tests their labels, as search does.
            let Some(tested) = crate::text_test::TextTest::new(test, wanted) else {
                return Bitmap::new(len, false);
            };
            let hits: Vec<bool> = spec.choices.iter().map(|label| tested.hits(label)).collect();
            Bitmap::from_fn(len, |row| {
                let label = usize::try_from(data[row]).ok().and_then(|at| hits.get(at));
                valid[row] && label.copied().unwrap_or(false)
            })
        }
        (Column::Float(data, valid), _) if !textual && value.as_whole().is_some() => {
            let wanted = value.as_whole().unwrap_or(0);
            Bitmap::from_fn(len, |row| {
                valid[row] && holds(compare_whole_float(wanted, data[row]).reverse(), test)
            })
        }
        (Column::Float(data, valid), _) if !textual && value.as_f64().is_some() => {
            let wanted = value.as_f64().unwrap_or(f64::NAN);
            Bitmap::from_fn(len, |row| valid[row] && holds(total(data[row], wanted), test))
        }
        (Column::Text(text), Value::Text(wanted)) if textual => {
            // Match each distinct string once, then look rows up.
            let Some(tested) = crate::text_test::TextTest::new(test, wanted) else {
                return Bitmap::new(len, false);
            };
            let hits: Vec<bool> =
                text.dictionary().iter().map(|entry| tested.hits(entry)).collect();
            let (codes, valid) = (text.codes(), text.validity());
            Bitmap::from_fn(len, |row| valid[row] && hits[codes[row] as usize])
        }
        (Column::Text(text), Value::Text(wanted)) if matches!(test, Compare::Eq | Compare::Ne) => {
            let equal = test == Compare::Eq;
            let (codes, valid) = (text.codes(), text.validity());
            match text.code_of(wanted) {
                Some(code) => {
                    Bitmap::from_fn(len, |row| valid[row] && (codes[row] == code) == equal)
                }
                None => Bitmap::from_fn(len, |row| valid[row] && !equal),
            }
        }
        (Column::Text(text), Value::Text(wanted)) => {
            // Order tests: placed among the dictionary's ranks once.
            let hits: Vec<bool> = crate::text_order::orderings(text, wanted, spec.natural_order)
                .into_iter()
                .map(|ordering| holds(ordering, test))
                .collect();
            let (codes, valid) = (text.codes(), text.validity());
            Bitmap::from_fn(len, |row| valid[row] && hits[codes[row] as usize])
        }
        _ => {
            let numeric = value.as_f64().is_some();
            Bitmap::from_fn(len, |row| {
                let cell = column.get(spec.ty, row);
                if cell.is_null() || cell.as_f64().is_some() != numeric || textual {
                    return false;
                }
                holds(compare(&cell, value), test)
            })
        }
    }
}

/// A float as a set key with the equality of [`total`]: every
/// not-a-number is one key and the two zeros are one.
fn float_key(value: f64) -> u64 {
    if value.is_nan() {
        f64::NAN.to_bits()
    } else if value == 0.0 {
        0
    } else {
        value.to_bits()
    }
}

/// The rows equal to any of `values`, in one pass over the rows for
/// the values a column keeps natively (each looked up once, in the
/// dictionary or a set); any other value is tested on its own, as
/// [`leaf`] tests it.
fn one_of(table: &Table, index: usize, values: &[Value]) -> Bitmap {
    let len = table.len();
    let Some((spec, column)) = table.column(index) else { return Bitmap::new(len, false) };
    let mut rest = Vec::new();
    let values = values.iter().filter(|value| !value.is_null());
    let mut out = match column {
        Column::Text(text) => {
            let mut hits = vec![false; text.dictionary().len()];
            for value in values {
                match value {
                    Value::Text(wanted) => {
                        if let Some(code) = text.code_of(wanted) {
                            hits[code as usize] = true;
                        }
                    }
                    other => rest.push(other),
                }
            }
            let (codes, valid) = (text.codes(), text.validity());
            Bitmap::from_fn(len, |row| valid[row] && hits[codes[row] as usize])
        }
        Column::Int(data, valid) => {
            let mut wanted = HashSet::new();
            for value in values {
                match value {
                    Value::Int(v) | Value::DateTime(v) | Value::Duration(v) => {
                        wanted.insert(i128::from(*v));
                    }
                    Value::Date(v) => _ = wanted.insert(i128::from(*v)),
                    Value::Choice(v) => _ = wanted.insert(i128::from(*v)),
                    Value::Ref(v) => _ = wanted.insert(i128::from(*v)),
                    other => rest.push(other),
                }
            }
            let unsigned = spec.ty == ColumnType::Ref;
            Bitmap::from_fn(len, |row| {
                let cell =
                    if unsigned { i128::from(data[row] as u64) } else { i128::from(data[row]) };
                valid[row] && wanted.contains(&cell)
            })
        }
        Column::Float(data, valid) => {
            let mut wanted = HashSet::new();
            for value in values {
                // A whole number no float holds exactly is tested one by
                // one, exactly, as `Eq` tests it; it must not round into
                // the set.
                let inexact = value.as_whole().is_some_and(|whole| whole as f64 as i128 != whole);
                match value.as_f64() {
                    Some(number) if !inexact => _ = wanted.insert(float_key(number)),
                    _ => rest.push(value),
                }
            }
            Bitmap::from_fn(len, |row| valid[row] && wanted.contains(&float_key(data[row])))
        }
        _ => {
            rest.extend(values);
            Bitmap::new(len, false)
        }
    };
    for value in rest {
        out.or(&leaf(table, index, Compare::Eq, value));
    }
    out
}

/// The rows a filter keeps. A filter nested deeper than
/// `MAX_FILTER_DEPTH` is refused.
pub fn matching(table: &Table, filter: &Filter) -> Result<Bitmap, SourceError> {
    if filter.deeper_than(MAX_FILTER_DEPTH) {
        return Err(SourceError::Limit("filter depth"));
    }
    walk(table, filter)
}

fn walk(table: &Table, filter: &Filter) -> Result<Bitmap, SourceError> {
    let len = table.len();
    Ok(match filter {
        Filter::All(parts) => {
            let mut out = Bitmap::new(len, true);
            for part in parts {
                out.and(&walk(table, part)?);
            }
            out
        }
        Filter::Any(parts) => {
            let mut out = Bitmap::new(len, false);
            for part in parts {
                out.or(&walk(table, part)?);
            }
            out
        }
        Filter::Not(inner) => {
            let mut out = walk(table, inner)?;
            out.not();
            out
        }
        Filter::Is { column, compare, value } => {
            if !known(*compare) {
                return Err(SourceError::Unsupported("this comparison"));
            }
            if let Value::Text(needle) = value
                && crate::text_test::is_text_test(*compare)
                && needle.len() > MAX_FILTER_TEXT_BYTES
            {
                return Err(SourceError::Limit("filter text"));
            }
            leaf(table, column_of(table, column)?, *compare, value)
        }
        Filter::OneOf { column, values } => one_of(table, column_of(table, column)?, values),
        Filter::IsNull { column } => {
            let index = column_of(table, column)?;
            let (_, data) = table.column(index).ok_or(SourceError::UnknownColumn)?;
            Bitmap::from_fn(len, |row| data.is_null(row))
        }
        Filter::Rows { ids } => {
            let mut keep = vec![false; len];
            for id in ids.iter() {
                if let Some(row) = table.row_of(*id) {
                    keep[row] = true;
                }
            }
            Bitmap::from_fn(len, |row| keep[row])
        }
        Filter::Named { column, name, params } => {
            let index = column_of(table, column)?;
            let ty = table.specs()[index].ty;
            let entry = table.functions().check_filter(name, ty, params)?;
            match (Functions::expand(entry, column, params), entry.test()) {
                (Some(inner), _) => walk(table, &inner)?,
                (None, Some(test)) => named(table, index, name, test, params)?,
                (None, None) => return Err(SourceError::Unsupported("this filter")),
            }
        }
        _ => return Err(SourceError::Unsupported("this filter")),
    })
}

/// The rows an app's registered filter keeps: each distinct string of
/// a text column is tested once, every other cell on its own; a null
/// cell fails. A test that panics is caught where the platform
/// unwinds, and refuses the query.
fn named(
    table: &Table,
    index: usize,
    name: &str,
    test: FilterTest,
    params: &[Value],
) -> Result<Bitmap, SourceError> {
    let len = table.len();
    let Some((spec, column)) = table.column(index) else { return Err(SourceError::UnknownColumn) };
    let run = || match column {
        Column::Text(text) => {
            let hits: Vec<bool> = (text.dictionary().iter())
                .map(|entry| test(&Value::Text(entry.clone()), params))
                .collect();
            let (codes, valid) = (text.codes(), text.validity());
            Bitmap::from_fn(len, |row| valid[row] && hits[codes[row] as usize])
        }
        _ => Bitmap::from_fn(len, |row| {
            let cell = column.get(spec.ty, row);
            !cell.is_null() && test(&cell, params)
        }),
    };
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(run))
        .map_err(|_| SourceError::FunctionMisuse(name.to_owned(), "failed when called"))
}

/// Whether this version knows how to test a comparison.
fn known(test: Compare) -> bool {
    matches!(
        test,
        Compare::Eq
            | Compare::Ne
            | Compare::Lt
            | Compare::Le
            | Compare::Gt
            | Compare::Ge
            | Compare::Contains
            | Compare::StartsWith
            | Compare::EndsWith
            | Compare::EqIgnoringCase
            | Compare::ContainsExact
            | Compare::StartsWithExact
            | Compare::EndsWithExact
    )
}

/// The rows whose text, in any of the given columns, contains the
/// search text. Case and accents are ignored.
pub fn search(table: &Table, text: &str, columns: &[usize]) -> Bitmap {
    let needle = fold(text.trim());
    let mut out = Bitmap::new(table.len(), needle.is_empty());
    if needle.is_empty() {
        return out;
    }
    for index in columns {
        let Some((spec, column)) = table.column(*index) else { continue };
        let hit = match column {
            Column::Text(text) => {
                let hits: Vec<bool> = text
                    .dictionary()
                    .iter()
                    .map(|entry| text_matches(entry, &needle, false))
                    .collect();
                let (codes, valid) = (text.codes(), text.validity());
                Bitmap::from_fn(table.len(), |row| valid[row] && hits[codes[row] as usize])
            }
            _ if spec.ty == ColumnType::Choice => {
                Bitmap::from_fn(table.len(), |row| match column.get(spec.ty, row) {
                    Value::Choice(choice) => spec
                        .choices
                        .get(choice as usize)
                        .is_some_and(|label| text_matches(label, &needle, false)),
                    _ => false,
                })
            }
            _ => continue,
        };
        out.or(&hit);
    }
    out
}

#[cfg(test)]
mod known_tests {
    use super::*;

    #[test]
    fn every_comparison_of_this_version_is_known() {
        use Compare as C;
        let text = [C::EndsWith, C::EqIgnoringCase, C::ContainsExact, C::StartsWithExact];
        for test in [C::Eq, C::Ne, C::Lt, C::Le, C::Gt, C::Ge, C::Contains, C::StartsWith]
            .into_iter()
            .chain(text)
            .chain([C::EndsWithExact])
        {
            assert!(known(test), "{test:?}");
        }
    }
}
