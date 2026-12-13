// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Properties: sort and filter agree with a plain model of the shared
//! semantics (`docs/spec/semantics.md`) on random tables and queries.
//!
//! - Sort: the rows come out as the model sorts them, key by key with
//!   `compare`, nulls last and not-a-number just before them in either
//!   direction, ties broken by row ID; the result is a permutation of
//!   the rows kept.
//! - Filter: the rows kept are exactly those the model keeps, for
//!   nested all, any and not groups of comparisons, value lists and
//!   null tests, and they come in the table's order when unsorted.
//!
//! Seeded: `GRID_PROP_SEED`, `GRID_PROP_CASES` and `GRID_PROP_BASE` as
//! `qa/props/harness.rs` says.

#[path = "../../../qa/props/harness.rs"]
mod harness;

use std::cmp::Ordering;

use grid_core::*;
use grid_query::{ViewRow, execute};
use harness::{Rng, check};

const TYPES: [ColumnType; 5] =
    [ColumnType::Text, ColumnType::Int, ColumnType::Float, ColumnType::Bool, ColumnType::Date];

/// A value of the type from a small pool, so ties are common.
fn value(rng: &mut Rng, ty: ColumnType) -> Value {
    match ty {
        ColumnType::Text => {
            let words = ["", "a", "A", "á", "b", "B", "ab", "Ab", "é", "e", "E", "ée", "z"];
            Value::text(rng.pick(&words))
        }
        ColumnType::Int => Value::Int(match rng.below(8) {
            0 => i64::MIN,
            1 => i64::MAX,
            _ => rng.range(-5, 5),
        }),
        ColumnType::Float => Value::Float(match rng.below(8) {
            0 => f64::NAN,
            1 => f64::NEG_INFINITY,
            2 => -0.0,
            _ => rng.range(-6, 6) as f64 / 2.0,
        }),
        ColumnType::Bool => Value::Bool(rng.coin()),
        _ => Value::Date(rng.range(-3, 3) as i32),
    }
}

fn cell(rng: &mut Rng, ty: ColumnType) -> Value {
    if rng.one_in(5) { Value::Null } else { value(rng, ty) }
}

fn table(rng: &mut Rng) -> (Table, Vec<ColumnType>) {
    let types: Vec<ColumnType> = (0..1 + rng.below(4)).map(|_| *rng.pick(&TYPES)).collect();
    let specs = types
        .iter()
        .enumerate()
        .map(|(at, ty)| ColumnSpec::new(&format!("c{at}"), &format!("C{at}"), *ty))
        .collect();
    let mut table = Table::new(specs);
    for _ in 0..rng.below(60) {
        let row: Vec<Value> = types.iter().map(|ty| cell(rng, *ty)).collect();
        table.push(&row).unwrap();
    }
    // Rows removed and moved, so IDs are neither dense nor in order.
    for _ in 0..rng.below(4) {
        if let Some(id) = table.row_ids().get(rng.below(table.len())).copied() {
            table.remove(id).unwrap();
        }
    }
    (table, types)
}

fn filter(rng: &mut Rng, types: &[ColumnType], depth: usize) -> Filter {
    let column = rng.below(types.len());
    let id = ColumnId::new(&format!("c{column}"));
    let ty = types[column];
    match rng.below(if depth == 0 { 3 } else { 6 }) {
        3 => Filter::All((0..rng.below(3)).map(|_| filter(rng, types, depth - 1)).collect()),
        4 => Filter::Any((0..rng.below(3)).map(|_| filter(rng, types, depth - 1)).collect()),
        5 => Filter::Not(Box::new(filter(rng, types, depth - 1))),
        0 => Filter::IsNull { column: id },
        1 => Filter::OneOf {
            column: id,
            values: (0..rng.below(3)).map(|_| value(rng, ty)).collect(),
        },
        _ => {
            let mut compares =
                vec![Compare::Eq, Compare::Ne, Compare::Lt, Compare::Le, Compare::Gt, Compare::Ge];
            if ty == ColumnType::Text {
                compares.extend([Compare::Contains, Compare::StartsWith]);
            }
            // Numbers are compared across their types too.
            let ty = match ty {
                ColumnType::Float if rng.coin() => ColumnType::Int,
                ColumnType::Int if rng.coin() => ColumnType::Float,
                other => other,
            };
            Filter::Is { column: id, compare: *rng.pick(&compares), value: value(rng, ty) }
        }
    }
}

/// The model of a filter: plain, row by row.
fn keeps(table: &Table, filter: &Filter, row: usize) -> bool {
    let get = |id: &ColumnId| table.get(row, table.column_index(id).unwrap());
    match filter {
        Filter::All(parts) => parts.iter().all(|part| keeps(table, part, row)),
        Filter::Any(parts) => parts.iter().any(|part| keeps(table, part, row)),
        Filter::Not(inner) => !keeps(table, inner, row),
        Filter::IsNull { column } => get(column).is_null(),
        Filter::OneOf { column, values } => {
            let cell = get(column);
            !cell.is_null() && values.iter().any(|v| compare(&cell, v) == Ordering::Equal)
        }
        Filter::Is { column, compare: how, value } => {
            let cell = get(column);
            if cell.is_null() {
                return false;
            }
            let order = compare(&cell, value);
            match how {
                Compare::Eq => order == Ordering::Equal,
                Compare::Ne => order != Ordering::Equal,
                Compare::Lt => order == Ordering::Less,
                Compare::Le => order != Ordering::Greater,
                Compare::Gt => order == Ordering::Greater,
                Compare::Ge => order != Ordering::Less,
                Compare::Contains => {
                    fold(cell.as_str().unwrap_or("")).contains(&fold(value.as_str().unwrap_or("")))
                }
                Compare::StartsWith => fold(cell.as_str().unwrap_or(""))
                    .starts_with(&fold(value.as_str().unwrap_or(""))),
                _ => unreachable!("the model knows every compare it makes"),
            }
        }
        _ => unreachable!("the model knows every filter it makes"),
    }
}

/// The model of a sort key: nulls last and not-a-number before them
/// whichever way it runs; values by `compare`, turned for descending.
fn by_key(a: &Value, b: &Value, direction: Direction) -> Ordering {
    match (a.class(), b.class()) {
        (0, 0) => match direction {
            Direction::Ascending => compare(a, b),
            Direction::Descending => compare(b, a),
        },
        (x, y) => x.cmp(&y),
    }
}

fn data_rows(result: &grid_query::ViewResult) -> Vec<RowId> {
    result
        .rows
        .iter()
        .filter_map(|row| match row {
            ViewRow::Data { id, .. } => Some(*id),
            _ => None,
        })
        .collect()
}

#[test]
fn filter_keeps_what_the_model_keeps() {
    check("filter_matches_model", 500, |rng| {
        let (table, types) = table(rng);
        let filter = filter(rng, &types, 3);
        let query = ViewQuery { filter: Some(filter.clone()), ..ViewQuery::default() };
        let result = execute(&table, &query).expect("a valid query runs");
        let expected: Vec<RowId> = (0..table.len())
            .filter(|row| keeps(&table, &filter, *row))
            .map(|row| table.row_id(row).unwrap())
            .collect();
        assert_eq!(data_rows(&result), expected, "filter {filter:?}");
        assert_eq!(result.matched, expected.len());
    });
}

#[test]
fn sort_orders_as_the_model_does() {
    check("sort_matches_model", 500, |rng| {
        let (table, types) = table(rng);
        let keys: Vec<SortKey> = (0..1 + rng.below(3))
            .map(|_| {
                let column = rng.below(types.len());
                let direction =
                    if rng.coin() { Direction::Ascending } else { Direction::Descending };
                SortKey { column: ColumnId::new(&format!("c{column}")), direction }
            })
            .collect();
        let filter = rng.coin().then(|| filter(rng, &types, 1));
        let query =
            ViewQuery { sort: keys.clone(), filter: filter.clone(), ..ViewQuery::default() };
        let result = execute(&table, &query).expect("a valid query runs");
        let mut expected: Vec<usize> = (0..table.len())
            .filter(|row| filter.as_ref().is_none_or(|f| keeps(&table, f, *row)))
            .collect();
        expected.sort_by(|a, b| {
            keys.iter()
                .map(|key| {
                    let at = table.column_index(&key.column).unwrap();
                    by_key(&table.get(*a, at), &table.get(*b, at), key.direction)
                })
                .find(|order| order.is_ne())
                .unwrap_or_else(|| table.row_id(*a).cmp(&table.row_id(*b)))
        });
        let expected: Vec<RowId> = expected.iter().map(|row| table.row_id(*row).unwrap()).collect();
        assert_eq!(data_rows(&result), expected, "sort {keys:?} filter {filter:?}");
    });
}
