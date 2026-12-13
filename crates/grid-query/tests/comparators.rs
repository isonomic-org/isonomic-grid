// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Sorting with a registered comparator, and sorting a column by the
//! values of another.

use std::cmp::Ordering;

use grid_core::*;
use grid_query::*;

use Direction::{Ascending as Up, Descending as Down};

fn key(name: &str, direction: Direction) -> SortKey {
    SortKey { column: ColumnId::new(name), direction }
}

fn by_length(a: &Value, b: &Value) -> Ordering {
    match (a, b) {
        (Value::Text(a), Value::Text(b)) => a.chars().count().cmp(&b.chars().count()),
        _ => Ordering::Equal,
    }
}

fn by_size(a: &Value, b: &Value) -> Ordering {
    match (a, b) {
        (Value::Float(a), Value::Float(b)) => a.abs().total_cmp(&b.abs()),
        _ => Ordering::Equal,
    }
}

fn all_equal(_: &Value, _: &Value) -> Ordering {
    Ordering::Equal
}

/// Says "less" or "greater" by a hash of both values: no order at all.
fn coin(a: &Value, b: &Value) -> Ordering {
    let text = |value: &Value| value.as_str().map(str::len).unwrap_or(0);
    if (text(a) * 7 + text(b) * 3) % 2 == 0 { Ordering::Less } else { Ordering::Greater }
}

/// A table with one column `v` sorted by `comparator`, holding `values`.
fn single(ty: ColumnType, comparator: Comparator, values: &[Value]) -> Table {
    let mut table = Table::new(vec![ColumnSpec::new("v", "V", ty).comparator("custom")]);
    table.register_comparator("custom", comparator);
    for value in values {
        table.push(std::slice::from_ref(value)).unwrap();
    }
    table
}

/// The places (in insertion order) of the rows of a sorted table.
fn sorted(table: &Table, sort: Vec<SortKey>) -> Vec<u64> {
    let result = execute(table, &ViewQuery { sort, ..Default::default() }).unwrap();
    result
        .rows
        .iter()
        .filter_map(|row| match row {
            ViewRow::Data { id, .. } => Some(id.0 - 1),
            _ => None,
        })
        .collect()
}

fn texts(values: &[Option<&str>]) -> Vec<Value> {
    values.iter().map(|value| value.map_or(Value::Null, Value::text)).collect()
}

#[test]
fn a_registered_comparator_orders_the_column() {
    let table = single(ColumnType::Text, by_length, &texts(&[Some("ccc"), Some("a"), Some("bb")]));
    assert_eq!(sorted(&table, vec![key("v", Up)]), [1, 2, 0]);
    assert_eq!(sorted(&table, vec![key("v", Down)]), [0, 2, 1]);
}

#[test]
fn nulls_and_not_a_number_stay_last_whatever_the_comparator() {
    let words = texts(&[None, Some("ccc"), Some("a"), None, Some("bb")]);
    let table = single(ColumnType::Text, by_length, &words);
    assert_eq!(sorted(&table, vec![key("v", Up)]), [2, 4, 1, 0, 3]);
    assert_eq!(sorted(&table, vec![key("v", Down)]), [1, 4, 2, 0, 3]);
    let numbers = [
        Value::Null,
        Value::Float(f64::NAN),
        Value::Float(-3.0),
        Value::Float(2.0),
        Value::Float(-1.0),
    ];
    let table = single(ColumnType::Float, by_size, &numbers);
    assert_eq!(sorted(&table, vec![key("v", Up)]), [4, 3, 2, 1, 0]);
    assert_eq!(sorted(&table, vec![key("v", Down)]), [2, 3, 4, 1, 0]);
}

#[test]
fn values_a_comparator_calls_equal_stay_in_row_id_order() {
    let words = texts(&[Some("b"), Some("a"), None, Some("c")]);
    let table = single(ColumnType::Text, all_equal, &words);
    assert_eq!(sorted(&table, vec![key("v", Up)]), [0, 1, 3, 2]);
    assert_eq!(sorted(&table, vec![key("v", Down)]), [0, 1, 3, 2]);
    // Equal values under a comparator leave the next key to decide.
    let mut table = Table::new(vec![
        ColumnSpec::new("w", "W", ColumnType::Text).comparator("length"),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    table.register_comparator("length", by_length);
    for (word, n) in [("aa", 3), ("b", 9), ("cc", 1), ("d", 5)] {
        table.push(&[Value::text(word), Value::Int(n)]).unwrap();
    }
    assert_eq!(sorted(&table, vec![key("w", Up), key("n", Up)]), [3, 1, 2, 0]);
}

#[test]
fn a_comparator_that_is_not_an_order_gives_one_order_without_panicking() {
    let words: Vec<Value> = (0..500).map(|n| Value::text(&"x".repeat(n % 13 + 1))).collect();
    let table = single(ColumnType::Text, coin, &words);
    let first = sorted(&table, vec![key("v", Up)]);
    assert_eq!(first, sorted(&table, vec![key("v", Up)]));
    let mut seen = first.clone();
    seen.sort_unstable();
    assert_eq!(seen, (0..500).collect::<Vec<_>>());
}

#[test]
fn a_comparator_the_table_does_not_know_is_refused() {
    let mut table =
        Table::new(vec![ColumnSpec::new("v", "V", ColumnType::Text).comparator("missing")]);
    table.push(&[Value::text("a")]).unwrap();
    let query = ViewQuery { sort: vec![key("v", Up)], ..Default::default() };
    assert!(matches!(execute(&table, &query), Err(SourceError::Unsupported(_))));
    assert!(matches!(check(&table, &query), Err(SourceError::Unsupported(_))));
    // Registered, both run it: checking keeps the table's comparators.
    table.register_comparator("missing", by_length);
    assert!(execute(&table, &query).is_ok());
    assert!(check(&table, &query).is_ok());
    // A filter on the column does not need its comparator.
    let mut table =
        Table::new(vec![ColumnSpec::new("v", "V", ColumnType::Text).comparator("missing")]);
    table.push(&[Value::text("a")]).unwrap();
    assert!(execute(&table, &ViewQuery::default()).is_ok());
}

fn statuses() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("status", "Status", ColumnType::Text).sort_by("weight"),
        ColumnSpec::new("weight", "Weight", ColumnType::Int),
    ]);
    for (status, weight) in [
        ("Open", Some(1)),
        ("Done", Some(3)),
        ("Blocked", Some(0)),
        ("Review", Some(2)),
        ("Unknown", None),
    ] {
        table.push(&[Value::text(status), weight.map_or(Value::Null, Value::Int)]).unwrap();
    }
    table
}

#[test]
fn a_column_sorts_by_the_values_of_another() {
    let table = statuses();
    assert_eq!(sorted(&table, vec![key("status", Up)]), [2, 0, 3, 1, 4]);
    assert_eq!(sorted(&table, vec![key("status", Down)]), [1, 3, 0, 2, 4]);
    // The other column sorts as itself.
    assert_eq!(sorted(&table, vec![key("weight", Up)]), [2, 0, 3, 1, 4]);
}

#[test]
fn sorting_by_another_column_follows_its_comparator_and_one_step_only() {
    let mut table = Table::new(vec![
        ColumnSpec::new("shown", "Shown", ColumnType::Int).sort_by("word"),
        ColumnSpec::new("word", "Word", ColumnType::Text).comparator("length").sort_by("shown"),
    ]);
    table.register_comparator("length", by_length);
    for (n, word) in [(1, "ccc"), (2, "a"), (3, "bb")] {
        table.push(&[Value::Int(n), Value::text(word)]).unwrap();
    }
    // "shown" reads "word" with its comparator; it does not go on to
    // "word"'s own sort_by, so no loop.
    assert_eq!(sorted(&table, vec![key("shown", Up)]), [1, 2, 0]);
    assert_eq!(sorted(&table, vec![key("word", Up)]), [0, 1, 2]);
}

#[test]
fn sorting_by_a_column_that_is_not_there_is_refused() {
    let table = Table::new(vec![ColumnSpec::new("v", "V", ColumnType::Text).sort_by("gone")]);
    let query = ViewQuery { sort: vec![key("v", Up)], ..Default::default() };
    assert_eq!(execute(&table, &query).err(), Some(SourceError::UnknownColumn));
}

/// Many rows under a comparator key and an integer key match a plain
/// sort of the same rows by the same rules.
#[test]
fn many_rows_match_a_plain_sort_by_the_same_rules() {
    let mut table = Table::new(vec![
        ColumnSpec::new("w", "W", ColumnType::Text).comparator("length"),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    table.register_comparator("length", by_length);
    let mut state = 7u64;
    let mut rows = Vec::new();
    for _ in 0..3000 {
        state = state.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let word = match state >> 60 {
            0 => Value::Null,
            len => Value::text(&"é".repeat(len as usize % 9)),
        };
        let n = Value::Int((state >> 20) as i64 % 5);
        table.push(&[word.clone(), n.clone()]).unwrap();
        rows.push((word, n));
    }
    for (first, second) in [(Up, Up), (Down, Up), (Up, Down), (Down, Down)] {
        let mut expected: Vec<u64> = (0..rows.len() as u64).collect();
        let turn = |ordering: Ordering, direction| match direction {
            Up => ordering,
            _ => ordering.reverse(),
        };
        expected.sort_by(|a, b| {
            let (wa, na) = &rows[*a as usize];
            let (wb, nb) = &rows[*b as usize];
            let words = match (wa.class(), wb.class()) {
                (0, 0) => turn(by_length(wa, wb), first),
                (x, y) => x.cmp(&y),
            };
            words.then(turn(compare(na, nb), second)).then(a.cmp(b))
        });
        assert_eq!(sorted(&table, vec![key("w", first), key("n", second)]), expected);
    }
}
