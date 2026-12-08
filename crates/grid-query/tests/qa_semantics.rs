// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared semantics at the edges of the types: aggregates over types
//! that are not quantities, integers against floats, and text tests
//! on choice columns. Cases that fail today are ignored with the
//! finding they belong to.

use std::time::{Duration, Instant};

use grid_core::*;
use grid_query::*;

fn col(name: &str) -> ColumnId {
    ColumnId::new(name)
}

fn table() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("c", "C", ColumnType::Choice).choices(&["low", "mid", "high"]),
        ColumnSpec::new("d", "D", ColumnType::Date),
        ColumnSpec::new("b", "B", ColumnType::Bool),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    let big = (1i64 << 53) + 1;
    table
        .push(&[Value::Choice(2), Value::Date(19_000), Value::Bool(true), Value::Int(big)])
        .unwrap();
    table.push(&[Value::Choice(1), Value::Date(19_001), Value::Bool(true), Value::Int(1)]).unwrap();
    table
}

#[test]
fn counts_min_and_max_work_on_every_type() {
    let table = table();
    let rows = [0u32, 1];
    for index in 0..4 {
        assert_eq!(aggregate(&table, index, AggregateFn::Count, &rows), Value::Int(2));
        assert_eq!(aggregate(&table, index, AggregateFn::CountValues, &rows), Value::Int(2));
    }
    assert_eq!(aggregate(&table, 0, AggregateFn::Min, &rows), Value::Choice(1));
    assert_eq!(aggregate(&table, 1, AggregateFn::Max, &rows), Value::Date(19_001));
    assert_eq!(aggregate(&table, 2, AggregateFn::CountDistinct, &rows), Value::Int(1));
}

#[test]
#[ignore = "QA-015: sums and averages of choices, dates and booleans add up indices and day counts"]
fn sums_of_what_is_not_a_quantity_are_null() {
    let table = table();
    for index in 0..3 {
        for function in [AggregateFn::Sum, AggregateFn::Average] {
            let value = aggregate(&table, index, function, &[0, 1]);
            assert_eq!(value, Value::Null, "{function:?} of column {index}");
        }
    }
}

#[test]
#[ignore = "QA-016: an integer is compared with a float in floating point, so large integers match the wrong float"]
fn an_integer_compares_with_a_float_exactly() {
    let table = table();
    let near = Value::Float((1u64 << 53) as f64);
    let filter = Filter::Is { column: col("n"), compare: Compare::Eq, value: near };
    assert_eq!(matching(&table, &filter).unwrap().count(), 0);
}

#[test]
#[ignore = "QA-018: a text test on a choice column matches nothing, though search and find match its labels"]
fn contains_on_a_choice_column_tests_its_labels() {
    let table = table();
    let query = ViewQuery { search: "hig".into(), ..ViewQuery::default() };
    assert_eq!(execute(&table, &query).unwrap().matched, 1);
    let filter =
        Filter::Is { column: col("c"), compare: Compare::Contains, value: Value::text("hig") };
    assert_eq!(matching(&table, &filter).unwrap().count(), 1);
}

#[test]
fn text_order_tests_agree_with_the_sort_order() {
    let mut table = Table::new(vec![ColumnSpec::new("s", "S", ColumnType::Text)]);
    for word in ["b", "B", "a", "é", "e", "f", "", "Z"] {
        table.push(&[Value::text(word)]).unwrap();
    }
    table.push(&[Value::Null]).unwrap();
    let sort = vec![SortKey { column: col("s"), direction: Direction::Ascending }];
    let sorted = execute(&table, &ViewQuery { sort, ..ViewQuery::default() }).unwrap();
    let order: Vec<Value> = sorted
        .rows
        .iter()
        .filter_map(|row| match row {
            ViewRow::Data { row, .. } => Some(table.get(*row as usize, 0)),
            _ => None,
        })
        .collect();
    // Every "less than" test keeps exactly the rows sorted before it.
    for (at, value) in order.iter().enumerate().filter(|(_, value)| !value.is_null()) {
        let filter = Filter::Is { column: col("s"), compare: Compare::Lt, value: value.clone() };
        let kept = matching(&table, &filter).unwrap().count();
        assert_eq!(kept, at, "rows less than {value:?}");
    }
}

#[test]
#[ignore = "QA-017: text order tests fold every row's text instead of using the dictionary's ranks"]
fn a_text_order_test_is_as_fast_as_an_equality_test() {
    let mut table = Table::new(vec![ColumnSpec::new("s", "S", ColumnType::Text)]);
    for at in 0..200_000 {
        table.push(&[Value::text(&format!("word {}", at % 1_000))]).unwrap();
    }
    let time = |compare| {
        let filter = Filter::Is { column: col("s"), compare, value: Value::text("word 5") };
        let started = Instant::now();
        let _ = matching(&table, &filter).unwrap();
        started.elapsed()
    };
    let (equal, less) = (time(Compare::Eq), time(Compare::Lt));
    assert!(less < equal * 10 + Duration::from_millis(1), "equal {equal:?}, less {less:?}");
}
