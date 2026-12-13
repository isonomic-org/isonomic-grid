// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text filter tests: ends with, equal ignoring case, the exact forms,
//! empty against null, and the limits on what a needle and a cell may
//! be.

use grid_core::limits::MAX_FILTER_TEXT_BYTES;
use grid_core::*;
use grid_query::*;

fn texts(values: &[Option<&str>]) -> Table {
    let mut table = Table::new(vec![ColumnSpec::new("v", "V", ColumnType::Text)]);
    for value in values {
        table.push(&[value.map_or(Value::Null, Value::text)]).unwrap();
    }
    table
}

fn kept(table: &Table, filter: &Filter) -> Vec<usize> {
    matching(table, filter).unwrap().ones().into_iter().map(|row| row as usize).collect()
}

fn is(compare: Compare, needle: &str) -> Filter {
    Filter::Is { column: ColumnId::new("v"), compare, value: Value::text(needle) }
}

#[test]
fn each_text_test_over_a_column() {
    let table = texts(&[Some("Zürich"), Some("Bazurka"), Some("zurich"), None, Some("")]);
    assert_eq!(kept(&table, &is(Compare::Contains, "ZUR")), [0, 1, 2]);
    assert_eq!(kept(&table, &is(Compare::StartsWith, "zu")), [0, 2]);
    assert_eq!(kept(&table, &is(Compare::EndsWith, "ich")), [0, 2]);
    assert_eq!(kept(&table, &is(Compare::EqIgnoringCase, "ZURICH")), [0, 2]);
    // Equality by `Eq` stays exact.
    assert_eq!(kept(&table, &is(Compare::Eq, "zurich")), [2]);
    assert_eq!(kept(&table, &is(Compare::ContainsExact, "zur")), [1, 2]);
    assert_eq!(kept(&table, &is(Compare::StartsWithExact, "Zü")), [0]);
    assert_eq!(kept(&table, &is(Compare::EndsWithExact, "ka")), [1]);
    // An empty needle keeps every row that is not null.
    assert_eq!(kept(&table, &is(Compare::EndsWith, "")), [0, 1, 2, 4]);
    // "Does not contain" keeps the nulls: they hold nothing.
    let not = Filter::Not(Box::new(is(Compare::Contains, "zur")));
    assert_eq!(kept(&table, &not), [3, 4]);
}

#[test]
fn is_empty_matches_empty_text_and_null_is_null_only_null() {
    let table = texts(&[Some(""), None, Some("a")]);
    let context = FilterContext { today: 0, utc_offset_minutes: 0, week_start: 0 };
    let spec = &table.specs()[0];
    let empty = ColumnFilter::new("v", Condition::IsEmpty).to_filter(spec, &context).unwrap();
    assert_eq!(kept(&table, &empty), [0, 1]);
    assert_eq!(kept(&table, &Filter::IsNull { column: ColumnId::new("v") }), [1]);
    let full = ColumnFilter::new("v", Condition::IsNotEmpty).to_filter(spec, &context).unwrap();
    assert_eq!(kept(&table, &full), [2]);
}

#[test]
fn text_tests_on_choices_test_the_labels() {
    let mut spec = ColumnSpec::new("v", "V", ColumnType::Choice);
    spec.choices = vec!["Zürich".into(), "Bern".into(), "Basel".into()];
    let mut table = Table::new(vec![spec]);
    for choice in [0, 1, 2, 0] {
        table.push(&[Value::Choice(choice)]).unwrap();
    }
    assert_eq!(kept(&table, &is(Compare::EndsWith, "RICH")), [0, 3]);
    assert_eq!(kept(&table, &is(Compare::EqIgnoringCase, "basel")), [2]);
    assert_eq!(kept(&table, &is(Compare::StartsWithExact, "b")), Vec::<usize>::new());
}

#[test]
fn a_needle_past_the_limit_is_refused_without_panic() {
    let table = texts(&[Some("a")]);
    let long = "a".repeat(MAX_FILTER_TEXT_BYTES + 1);
    for compare in [Compare::Contains, Compare::EndsWithExact] {
        let refused = matching(&table, &is(compare, &long));
        assert!(matches!(refused, Err(SourceError::Limit(_))), "{compare:?}");
    }
    let query = ViewQuery { filter: Some(is(Compare::Contains, &long)), ..Default::default() };
    assert!(execute(&table, &query).is_err());
    // At the limit it runs. Equality by code is not a text test and
    // takes any length.
    let at = "a".repeat(MAX_FILTER_TEXT_BYTES);
    assert_eq!(kept(&table, &is(Compare::Contains, &at)), Vec::<usize>::new());
    assert_eq!(kept(&table, &is(Compare::Eq, &long)), Vec::<usize>::new());
}

#[test]
fn a_mebibyte_cell_is_searched_to_its_end() {
    // A cell as large as a table takes by default: 1 MiB.
    let mut big = "ab".repeat((1 << 19) - 4);
    big.push_str("Zürich");
    assert!(big.len() <= 1 << 20);
    let table = texts(&[Some(&big), Some("x")]);
    assert_eq!(kept(&table, &is(Compare::Contains, "ZURICH")), [0]);
    assert_eq!(kept(&table, &is(Compare::EndsWith, "rich")), [0]);
    assert_eq!(kept(&table, &is(Compare::ContainsExact, "abZü")), [0]);
}

#[test]
fn the_shared_cases_pass() {
    let failures = grid_query::semantics::check(execute);
    assert!(failures.is_empty(), "{failures:#?}");
}
