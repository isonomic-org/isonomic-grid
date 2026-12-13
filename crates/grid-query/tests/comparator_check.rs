// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The comparator check, and comparator ranks kept between sorts.

use std::cmp::Ordering;

use grid_core::*;
use grid_query::*;

fn by_length(a: &Value, b: &Value) -> Ordering {
    let len = |v: &Value| v.as_str().map_or(0, |t| t.chars().count());
    len(a).cmp(&len(b))
}

fn backwards(a: &Value, b: &Value) -> Ordering {
    let (a, b) = (a.as_str().unwrap_or(""), b.as_str().unwrap_or(""));
    a.chars().rev().cmp(b.chars().rev())
}

/// Rock beats scissors beats paper beats rock: a cycle.
fn hands(a: &Value, b: &Value) -> Ordering {
    let at = |v: &Value| ["rock", "paper", "scissors"].iter().position(|h| Some(*h) == v.as_str());
    match (at(a), at(b)) {
        (Some(x), Some(y)) if x == y => Ordering::Equal,
        (Some(x), Some(y)) if (x + 1) % 3 == y => Ordering::Less,
        _ => Ordering::Greater,
    }
}

fn never_equal(_: &Value, _: &Value) -> Ordering {
    Ordering::Less
}

fn texts(list: &[&str]) -> Vec<Value> {
    list.iter().map(|t| Value::text(t)).collect()
}

#[test]
fn a_total_order_has_no_faults() {
    let values = texts(&["ccc", "a", "bb", "dd", "", "e"]);
    assert_eq!(comparator_faults(&values, by_length), None);
    assert_eq!(comparator_faults(&values, backwards), None);
    assert_eq!(comparator_faults(&[], by_length), None);
    let with_nulls = vec![Value::Null, Value::Float(f64::NAN), Value::text("x")];
    // Only one value is compared, and it is unequal to itself.
    assert!(comparator_faults(&with_nulls, never_equal).is_some());
    assert_eq!(comparator_faults(&with_nulls[..2], never_equal), None);
}

#[test]
fn faults_are_found() {
    let cycle = comparator_faults(&texts(&["rock", "paper", "scissors"]), hands).expect("a cycle");
    assert!(cycle.a_to_b.is_gt() || cycle.a_to_b != cycle.b_to_a.reverse());
    let own = comparator_faults(&texts(&["x", "y"]), never_equal).expect("unequal to itself");
    assert_eq!(own.a, own.b);
    let many: Vec<Value> = (0..200).map(|i| Value::text(&format!("v{i}"))).collect();
    assert!(comparator_faults(&many, never_equal).is_some());
}

fn table() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("word", "Word", ColumnType::Text).comparator("order"),
        ColumnSpec::new("plain", "Plain", ColumnType::Text),
    ]);
    table.register_comparator("order", backwards);
    for word in ["ab", "ba", "ca", "zz", "ab"] {
        table.push(&[Value::text(word), Value::text(word)]).unwrap();
    }
    table
}

fn words(table: &Table) -> Vec<Value> {
    let query =
        ViewQuery { sort: vec![SortKey::new("word", Direction::Ascending)], ..Default::default() };
    let result = execute(table, &query).unwrap();
    result
        .rows
        .iter()
        .filter_map(|row| match row {
            ViewRow::Data { row, .. } => Some(table.get(*row as usize, 0)),
            _ => None,
        })
        .collect()
}

#[test]
fn ranks_are_kept_and_follow_changes() {
    let mut table = table();
    let first = words(&table);
    assert_eq!(first, texts(&["ba", "ca", "ab", "ab", "zz"]));
    assert_eq!(words(&table), first);
    // Another comparator under the same name.
    table.register_comparator("order", by_length);
    assert_eq!(words(&table), texts(&["ab", "ba", "ca", "zz", "ab"]));
    table.register_comparator("order", backwards);
    assert_eq!(words(&table), first);
    // A new string drops the kept ranks.
    table.push(&[Value::text("aa")]).unwrap();
    assert_eq!(words(&table), texts(&["aa", "ba", "ca", "ab", "ab", "zz"]));
    let id = table.row_id(0).unwrap();
    table.set(id, 0, &Value::text("zy")).unwrap();
    assert_eq!(words(&table), texts(&["aa", "ba", "ca", "ab", "zy", "zz"]));
}

#[test]
fn a_column_is_checked_by_its_comparator() {
    let mut table = table();
    assert_eq!(column_comparator_faults(&table, &ColumnId::new("word")), Ok(None));
    assert_eq!(column_comparator_faults(&table, &ColumnId::new("plain")), Ok(None));
    assert_eq!(
        column_comparator_faults(&table, &ColumnId::new("none")),
        Err(SourceError::UnknownColumn)
    );
    table.register_comparator("order", never_equal);
    assert!(column_comparator_faults(&table, &ColumnId::new("word")).unwrap().is_some());
}
