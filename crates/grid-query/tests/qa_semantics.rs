// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Shared semantics at the edges of the types: aggregates over types
//! that are not quantities, integers against floats, and text tests
//! on choice columns, and text order tests against strings the
//! column does not hold. The time a text order test takes is measured
//! by the `costs` example; the work it does is checked by a unit test
//! beside the filter.

use std::cmp::Ordering;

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
fn an_integer_compares_with_a_float_exactly() {
    let table = table();
    let near = Value::Float((1u64 << 53) as f64);
    let filter = Filter::Is { column: col("n"), compare: Compare::Eq, value: near };
    assert_eq!(matching(&table, &filter).unwrap().count(), 0);
}

#[test]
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
fn sums_of_numbers_stay_numbers() {
    let mut table = Table::new(vec![
        ColumnSpec::new("t", "T", ColumnType::Duration),
        ColumnSpec::new("f", "F", ColumnType::Float),
    ]);
    table.push(&[Value::Duration(5), Value::Float(1.5)]).unwrap();
    table.push(&[Value::Duration(7), Value::Float(2.5)]).unwrap();
    assert_eq!(aggregate(&table, 0, AggregateFn::Sum, &[0, 1]), Value::Duration(12));
    assert_eq!(aggregate(&table, 0, AggregateFn::Average, &[0, 1]), Value::Duration(6));
    // Past the range of a duration the sum is a float of microseconds;
    // the average always fits.
    let mut long = Table::new(vec![ColumnSpec::new("t", "T", ColumnType::Duration)]);
    for micros in [i64::MAX, i64::MAX - 2] {
        long.push(&[Value::Duration(micros)]).unwrap();
    }
    let sum = aggregate(&long, 0, AggregateFn::Sum, &[0, 1]);
    assert_eq!(sum, Value::Float(2.0 * i64::MAX as f64));
    assert_eq!(aggregate(&long, 0, AggregateFn::Average, &[0, 1]), Value::Duration(i64::MAX - 1));
    assert_eq!(aggregate(&table, 1, AggregateFn::Average, &[0, 1]), Value::Float(2.0));
}

#[test]
fn integers_and_floats_order_exactly_both_ways() {
    let big = (1i64 << 53) + 1;
    let mut ints = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
    let mut floats = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Float)]);
    for (int, float) in [(big, (1u64 << 53) as f64), (i64::MAX, f64::NAN), (2, 2.5)] {
        ints.push(&[Value::Int(int)]).unwrap();
        floats.push(&[Value::Float(float)]).unwrap();
    }
    let count = |table: &Table, compare, value| {
        let filter = Filter::Is { column: col("n"), compare, value };
        matching(table, &filter).unwrap().count()
    };
    // 2^53 + 1 is above the float 2^53; i64::MAX is below the float
    // 2^63, though it rounds to it; 2 is below 2.5.
    assert_eq!(count(&ints, Compare::Gt, Value::Float((1u64 << 53) as f64)), 2);
    assert_eq!(count(&ints, Compare::Lt, Value::Float((1u64 << 63) as f64)), 3);
    assert_eq!(count(&ints, Compare::Lt, Value::Float(2.5)), 1);
    assert_eq!(count(&ints, Compare::Lt, Value::Float(f64::NAN)), 3);
    assert_eq!(count(&ints, Compare::Gt, Value::Float(f64::NEG_INFINITY)), 3);
    // The other way: not-a-number lies above every integer.
    assert_eq!(count(&floats, Compare::Lt, Value::Int(big)), 2);
    assert_eq!(count(&floats, Compare::Eq, Value::Int(big)), 0);
    assert_eq!(count(&floats, Compare::Gt, Value::Int(i64::MAX)), 1);
    assert_eq!(count(&floats, Compare::Le, Value::Int(2)), 0);
    // A checklist agrees with `Eq`: 2^53 + 1 is not the float 2^53.
    let one_of = |values: Vec<Value>| {
        matching(&floats, &Filter::OneOf { column: col("n"), values }).unwrap().count()
    };
    assert_eq!(one_of(vec![Value::Int(big)]), 0);
    assert_eq!(one_of(vec![Value::Int(big - 1)]), 1);
    assert_eq!(one_of(vec![Value::Int(big), Value::Float(2.5)]), 1);
    // And the shared order agrees.
    assert_eq!(compare(&Value::Int(big), &Value::Float((1u64 << 53) as f64)), Ordering::Greater);
    assert_eq!(compare(&Value::Float(2.5), &Value::Int(2)), Ordering::Greater);
    assert_eq!(compare(&Value::Float(-0.0), &Value::Int(0)), Ordering::Equal);
}

#[test]
fn text_tests_on_choices_fold_case_and_accents() {
    let mut table =
        Table::new(vec![ColumnSpec::new("c", "C", ColumnType::Choice).choices(&["Été", "hiver"])]);
    for choice in [0, 1, 0] {
        table.push(&[Value::Choice(choice)]).unwrap();
    }
    table.push(&[Value::Null]).unwrap();
    let count = |compare, text: &str| {
        let filter = Filter::Is { column: col("c"), compare, value: Value::text(text) };
        matching(&table, &filter).unwrap().count()
    };
    assert_eq!(count(Compare::Contains, "ETE"), 2);
    assert_eq!(count(Compare::StartsWith, "hi"), 1);
    assert_eq!(count(Compare::StartsWith, "ver"), 0);
    assert_eq!(count(Compare::Contains, ""), 3);
}

#[test]
fn text_order_tests_agree_with_the_shared_order_for_any_text() {
    let words = ["b", "B", "a", "é", "e", "f", "", "Z", "ab"];
    let mut table = Table::new(vec![ColumnSpec::new("s", "S", ColumnType::Text)]);
    for word in words {
        table.push(&[Value::text(word)]).unwrap();
    }
    table.push(&[Value::Null]).unwrap();
    for wanted in ["", "A", "aa", "E", "è", "ez", "zz", "b", "é"] {
        let wanted = Value::text(wanted);
        for test in [Compare::Lt, Compare::Le, Compare::Gt, Compare::Ge, Compare::Ne] {
            let expected = words
                .iter()
                .filter(|word| {
                    let ordering = compare(&Value::text(word), &wanted);
                    match test {
                        Compare::Lt => ordering.is_lt(),
                        Compare::Le => ordering.is_le(),
                        Compare::Gt => ordering.is_gt(),
                        Compare::Ge => ordering.is_ge(),
                        _ => ordering.is_ne(),
                    }
                })
                .count();
            let filter = Filter::Is { column: col("s"), compare: test, value: wanted.clone() };
            assert_eq!(matching(&table, &filter).unwrap().count(), expected, "{test:?} {wanted:?}");
        }
    }
}
