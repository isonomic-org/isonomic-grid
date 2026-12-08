// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A checklist (`Filter::OneOf`) keeps exactly the rows that one
//! equality test per value would keep, for every kind of column and
//! value, and a long checklist over many rows is one pass.

use grid_core::*;
use grid_query::*;

fn col(name: &str) -> ColumnId {
    ColumnId::new(name)
}

fn table() -> Table {
    let mut choice = ColumnSpec::new("c", "C", ColumnType::Choice);
    choice.choices = vec!["low".into(), "mid".into(), "high".into()];
    let mut table = Table::new(vec![
        ColumnSpec::new("i", "I", ColumnType::Int),
        ColumnSpec::new("x", "X", ColumnType::Float),
        ColumnSpec::new("s", "S", ColumnType::Text),
        ColumnSpec::new("d", "D", ColumnType::Date),
        ColumnSpec::new("r", "R", ColumnType::Ref),
        ColumnSpec::new("b", "B", ColumnType::Bool),
        ColumnSpec::new("m", "M", ColumnType::Decimal),
        choice,
    ]);
    let floats = [0.0, -0.0, 1.5, f64::NAN, -2.0, 3.0];
    let texts = ["a", "A", "é", "e", "", "bb"];
    let refs = [0, 1, u64::MAX, u64::MAX - 1, 1 << 63];
    for n in 0..240usize {
        let null = n % 7 == 0;
        let pick = |value: Value| if null { Value::Null } else { value };
        table
            .push(&[
                pick(Value::Int(n as i64 % 9 - 4)),
                pick(Value::Float(floats[n % floats.len()])),
                pick(Value::text(texts[n % texts.len()])),
                pick(Value::Date(n as i32 % 5 - 2)),
                pick(Value::Ref(refs[n % refs.len()])),
                pick(Value::Bool(n % 3 == 0)),
                pick(Value::Decimal(Decimal { mantissa: n as i128 % 4 * 5, scale: 1 })),
                pick(Value::Choice(n as u32 % 3)),
            ])
            .unwrap();
    }
    table
}

fn rows(table: &Table, filter: &Filter) -> Vec<u32> {
    matching(table, filter).unwrap().ones()
}

#[test]
fn a_checklist_keeps_what_one_test_per_value_keeps() {
    let table = table();
    let values = vec![
        Value::Null,
        Value::Int(-4),
        Value::Int(2),
        Value::Int(0),
        Value::Float(0.0),
        Value::Float(-0.0),
        Value::Float(1.5),
        Value::Float(f64::NAN),
        Value::Float(-2.0),
        Value::text("a"),
        Value::text("é"),
        Value::text(""),
        Value::text("absent"),
        Value::Date(-2),
        Value::Date(1),
        Value::Ref(u64::MAX),
        Value::Ref(1 << 63),
        Value::Ref(1),
        Value::Bool(true),
        Value::Decimal(Decimal { mantissa: 10, scale: 1 }),
        Value::Decimal(Decimal { mantissa: 15, scale: 1 }),
        Value::Choice(2),
        Value::Duration(3),
        Value::DateTime(0),
    ];
    for name in ["i", "x", "s", "d", "r", "b", "m", "c"] {
        let one_by_one = Filter::Any(
            values
                .iter()
                .map(|value| Filter::Is {
                    column: col(name),
                    compare: Compare::Eq,
                    value: value.clone(),
                })
                .collect(),
        );
        let checklist = Filter::OneOf { column: col(name), values: values.clone() };
        let kept = rows(&table, &checklist);
        assert_eq!(kept, rows(&table, &one_by_one), "column {name}");
        assert!(!kept.is_empty(), "column {name}");
        let none = Filter::OneOf { column: col(name), values: vec![] };
        assert!(rows(&table, &none).is_empty(), "column {name}");
    }
}

/// Ten thousand values over a hundred thousand rows. One pass per
/// value would be a billion tests; one pass over the rows is quick even
/// in a debug build.
#[test]
fn a_long_checklist_over_many_rows_is_one_pass() {
    let mut table = Table::new(vec![
        ColumnSpec::new("s", "S", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
        ColumnSpec::new("x", "X", ColumnType::Float),
    ]);
    for n in 0..100_000i64 {
        let key = n % 20_000;
        table
            .push(&[Value::text(&format!("v{key}")), Value::Int(key), Value::Float(key as f64)])
            .unwrap();
    }
    let texts = (0..10_000).map(|n| Value::text(&format!("v{}", n * 2))).collect();
    let numbers: Vec<Value> = (0..10_000).map(|n| Value::Int(n * 2)).collect();
    let floats = (0..10_000).map(|n| Value::Float((n * 2) as f64)).collect();
    for (name, values) in [("s", texts), ("n", numbers.clone()), ("x", floats)] {
        let kept = rows(&table, &Filter::OneOf { column: col(name), values });
        assert_eq!(kept.len(), 50_000, "column {name}");
        assert!(kept.iter().all(|row| row % 2 == 0), "column {name}");
    }
    let left_out = ColumnFilter::new("n", Condition::NotInSet(numbers));
    let context = FilterContext { today: 0, utc_offset_minutes: 0, week_start: 0 };
    let filter = left_out.to_filter(&table.specs()[1], &context).unwrap();
    assert_eq!(rows(&table, &filter).len(), 50_000);
}
