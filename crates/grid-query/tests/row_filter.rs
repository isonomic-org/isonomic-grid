// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A filter asked of one row at a time keeps exactly the rows the
//! executor's filter keeps, and refuses what it refuses, over seeded
//! random tables and filters.

use grid_core::{ColumnId, ColumnSpec, ColumnType, Compare, Filter, Table, Value};
use grid_query::{RowFilter, matching};

struct Seed(u64);

impl Seed {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        self.0 >> 33
    }
    fn below(&mut self, n: u64) -> u64 {
        self.next() % n
    }
}

const WORDS: [&str; 8] = ["apple", "Äpfel", "banana", "APPLE", "cherry", "", "item 10", "item 9"];

fn table(seed: &mut Seed) -> Table {
    let mut natural = ColumnSpec::new("nat", "Nat", ColumnType::Text);
    natural.natural_order = true;
    let mut choice = ColumnSpec::new("c", "C", ColumnType::Choice);
    choice.choices = vec!["red".into(), "Green".into(), "blue".into()];
    let specs = vec![
        ColumnSpec::new("i", "I", ColumnType::Int),
        ColumnSpec::new("f", "F", ColumnType::Float),
        ColumnSpec::new("t", "T", ColumnType::Text),
        natural,
        choice,
        ColumnSpec::new("b", "B", ColumnType::Bool),
        ColumnSpec::new("d", "D", ColumnType::Date),
    ];
    let mut table = Table::new(specs);
    for _ in 0..300 {
        let null = |seed: &mut Seed| seed.below(6) == 0;
        let row = [
            if null(seed) { Value::Null } else { Value::Int(seed.below(21) as i64 - 10) },
            match seed.below(8) {
                0 => Value::Null,
                1 => Value::Float(f64::NAN),
                2 => Value::Float(-0.0),
                _ => Value::Float(seed.below(41) as f64 / 4.0 - 5.0),
            },
            if null(seed) { Value::Null } else { Value::text(WORDS[seed.below(8) as usize]) },
            if null(seed) { Value::Null } else { Value::text(WORDS[seed.below(8) as usize]) },
            if null(seed) { Value::Null } else { Value::Choice(seed.below(3) as u32) },
            if null(seed) { Value::Null } else { Value::Bool(seed.below(2) == 0) },
            if null(seed) { Value::Null } else { Value::Date(seed.below(30) as i32) },
        ];
        table.push(&row).unwrap();
    }
    table
}

const TESTS: [Compare; 13] = [
    Compare::Eq,
    Compare::Ne,
    Compare::Lt,
    Compare::Le,
    Compare::Gt,
    Compare::Ge,
    Compare::Contains,
    Compare::StartsWith,
    Compare::EndsWith,
    Compare::EqIgnoringCase,
    Compare::ContainsExact,
    Compare::StartsWithExact,
    Compare::EndsWithExact,
];

fn value(seed: &mut Seed) -> Value {
    match seed.below(9) {
        0 => Value::Null,
        1 => Value::Int(seed.below(21) as i64 - 10),
        2 => Value::Float(seed.below(41) as f64 / 4.0 - 5.0),
        3 => Value::Float(f64::NAN),
        4 => Value::Bool(seed.below(2) == 0),
        5 => Value::Date(seed.below(30) as i32),
        6 => Value::Choice(seed.below(4) as u32),
        7 => Value::text(["app", "PL", "item 10", "item 50", "zzz"][seed.below(5) as usize]),
        _ => Value::text(WORDS[seed.below(8) as usize]),
    }
}

fn filter(seed: &mut Seed, depth: usize) -> Filter {
    let column =
        ColumnId::new(["i", "f", "t", "nat", "c", "b", "d", "missing"][seed.below(8) as usize]);
    match seed.below(if depth == 0 { 3 } else { 6 }) {
        0 => Filter::Is { column, compare: TESTS[seed.below(13) as usize], value: value(seed) },
        1 => Filter::IsNull { column },
        2 => Filter::OneOf { column, values: (0..seed.below(4)).map(|_| value(seed)).collect() },
        3 => Filter::All((0..seed.below(3) + 1).map(|_| filter(seed, depth - 1)).collect()),
        4 => Filter::Any((0..seed.below(3) + 1).map(|_| filter(seed, depth - 1)).collect()),
        _ => Filter::Not(Box::new(filter(seed, depth - 1))),
    }
}

#[test]
fn rows_asked_one_at_a_time_match_the_executors_filter() {
    let mut seed = Seed(20261227);
    let mut checked = 0;
    for _ in 0..20 {
        let table = table(&mut seed);
        for _ in 0..200 {
            let filter = filter(&mut seed, 3);
            match (matching(&table, &filter), RowFilter::new(&table, &filter)) {
                (Ok(kept), Ok(test)) => {
                    for row in 0..table.len() {
                        assert_eq!(test.matches(row), kept.get(row), "row {row} of {filter:?}");
                    }
                    checked += 1;
                }
                (Err(a), Err(b)) => assert_eq!(a, b, "{filter:?}"),
                (a, b) => panic!("{filter:?}: {:?} against {:?}", a.err(), b.err()),
            }
        }
    }
    assert!(checked > 1_000, "{checked} filters checked");
}

#[test]
fn too_deep_a_filter_is_refused_and_rows_past_the_end_pass_nothing() {
    let mut seed = Seed(1);
    let table = table(&mut seed);
    let mut deep = Filter::IsNull { column: ColumnId::new("i") };
    for _ in 0..17 {
        deep = Filter::Not(Box::new(deep));
    }
    assert!(RowFilter::new(&table, &deep).is_err());
    let any = Filter::Not(Box::new(Filter::IsNull { column: ColumnId::new("i") }));
    let test = RowFilter::new(&table, &any).unwrap();
    assert!(!test.matches(table.len()) && !test.matches(usize::MAX));
}
