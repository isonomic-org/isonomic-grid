// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A text column in natural order: digit runs sort as numbers, and
//! sorting, groups and order tests agree on it. A column without the
//! option keeps the default order.

use grid_core::*;
use grid_query::*;

const WORDS: [&str; 6] = ["item 10", "item 2", "Item 1", "", "item 02", "item 1"];

fn table(natural: bool) -> Table {
    let spec = ColumnSpec::new("s", "S", ColumnType::Text);
    let spec = if natural { spec.natural_order() } else { spec };
    let mut table = Table::new(vec![spec]);
    for word in WORDS {
        table.push(&[Value::text(word)]).unwrap();
    }
    table.push(&[Value::Null]).unwrap();
    table
}

fn texts(table: &Table, query: &ViewQuery) -> Vec<String> {
    let result = execute(table, query).unwrap();
    result
        .rows
        .iter()
        .filter_map(|row| match row {
            ViewRow::Data { row, .. } => Some(match table.get(*row as usize, 0) {
                Value::Text(text) => text.to_string(),
                _ => "null".to_owned(),
            }),
            _ => None,
        })
        .collect()
}

fn sorted(direction: Direction) -> ViewQuery {
    ViewQuery { sort: vec![SortKey::new("s", direction)], ..Default::default() }
}

#[test]
fn digit_runs_sort_as_numbers_nulls_last_both_ways() {
    let table = table(true);
    assert_eq!(
        texts(&table, &sorted(Direction::Ascending)),
        ["", "Item 1", "item 1", "item 02", "item 2", "item 10", "null"]
    );
    assert_eq!(
        texts(&table, &sorted(Direction::Descending)),
        ["item 10", "item 2", "item 02", "item 1", "Item 1", "", "null"]
    );
}

#[test]
fn without_the_option_text_keeps_the_default_order() {
    let table = table(false);
    assert_eq!(
        texts(&table, &sorted(Direction::Ascending)),
        ["", "item 02", "Item 1", "item 1", "item 10", "item 2", "null"]
    );
}

#[test]
fn order_tests_follow_natural_order() {
    let table = table(true);
    let below = |wanted: &str| ViewQuery {
        filter: Some(Filter::Is {
            column: ColumnId::new("s"),
            compare: Compare::Lt,
            value: Value::text(wanted),
        }),
        ..sorted(Direction::Ascending)
    };
    // In the dictionary, and not.
    assert_eq!(texts(&table, &below("item 10")), ["", "Item 1", "item 1", "item 02", "item 2"]);
    assert_eq!(texts(&table, &below("item 3")), ["", "Item 1", "item 1", "item 02", "item 2"]);
    // "item 01" ties "Item 1" on the number and then comes first, by
    // folded form, so only the empty text is below it.
    assert_eq!(texts(&table, &below("item 01")), [""]);
    assert_eq!(texts(&table, &below("item 1")), ["", "Item 1"]);
}

#[test]
fn groups_and_facets_follow_natural_order() {
    let table = table(true);
    let query = ViewQuery { group_by: vec![ColumnId::new("s")], ..Default::default() };
    let result = execute(&table, &query).unwrap();
    let keys: Vec<Value> = (result.rows.iter())
        .filter_map(|row| match row {
            ViewRow::Group { path, .. } => path.last().cloned(),
            _ => None,
        })
        .collect();
    let want: Vec<Value> = ["", "Item 1", "item 1", "item 02", "item 2", "item 10"]
        .iter()
        .map(|word| Value::text(word))
        .chain([Value::Null])
        .collect();
    assert_eq!(keys, want);
}

#[test]
fn natural_ranks_are_kept_apart_and_recomputed_once() {
    let mut table = table(true);
    let ranks = |table: &Table| match table.column(0) {
        Some((_, Column::Text(text))) => (text.natural_ranks(), text.ranks()),
        _ => panic!("a text column"),
    };
    let (natural, plain) = ranks(&table);
    assert_ne!(natural, plain);
    assert!(std::sync::Arc::ptr_eq(&natural, &ranks(&table).0));
    table.push(&[Value::text("item 3")]).unwrap();
    let (again, _) = ranks(&table);
    assert_eq!(again.len(), natural.len() + 1);
    assert_eq!(texts(&table, &sorted(Direction::Ascending))[5..], ["item 3", "item 10", "null"]);
}

#[test]
fn a_hundred_digit_run_and_replacement_characters_sort_without_panic() {
    let spec = ColumnSpec::new("s", "S", ColumnType::Text).natural_order();
    let mut table = Table::new(vec![spec]);
    let huge = format!("n{}", "9".repeat(100));
    let bigger = format!("n1{}", "0".repeat(100));
    for word in [bigger.as_str(), "n5", huge.as_str(), "\u{FFFD}\u{FFFD}1", "\u{FFFD}"] {
        table.push(&[Value::text(word)]).unwrap();
    }
    let order = texts(&table, &sorted(Direction::Ascending));
    assert_eq!(order[..3], ["n5".to_owned(), huge, bigger]);
    assert_eq!(order[3..], ["\u{FFFD}", "\u{FFFD}\u{FFFD}1"]);
}
