// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_core::limits::MAX_SEARCH_WORDS;
use grid_core::{ColumnSpec, ColumnType, SearchOptions, Table, Value};

use super::{search, search_problem, search_with, search_words};

fn table() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("a", "A", ColumnType::Text),
        ColumnSpec::new("b", "B", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    for (a, b) in [("Zürich", "Basel"), ("zurich", "cat"), ("ZURICH", "category")] {
        let _ = table.push(&[Value::text(a), Value::text(b), Value::Int(1)]);
    }
    table
}

fn rows(text: &str, options: SearchOptions) -> Vec<u32> {
    search_with(&table(), text, &options, &[0, 1, 2]).ones()
}

#[test]
fn words_split_on_spaces_and_quotes() {
    assert_eq!(search_words("  a  b "), ["a", "b"]);
    assert_eq!(search_words(r#""new york"city"#), ["new york", "city"]);
    assert_eq!(search_words(r#"a "unclosed phrase"#), ["a", "unclosed phrase"]);
    assert_eq!(search_words(r#"a "" b"#), ["a", "b"]);
    assert!(search_words("").is_empty());
}

#[test]
fn a_thousand_words_are_capped() {
    let text = vec!["w"; 1_000].join(" ");
    assert_eq!(search_words(&text).len(), MAX_SEARCH_WORDS);
}

#[test]
fn each_word_may_sit_in_a_different_column() {
    let words = SearchOptions::default().words(true);
    assert_eq!(rows("zur basel", words), [0]);
    assert_eq!(rows("basel zur", words), [0]);
    assert_eq!(rows("zur", words), [0, 1, 2]);
    // Without words, the text is looked for whole, as in 1.0.
    assert!(search(&table(), "zur basel", &[0, 1]).ones().is_empty());
    assert!(rows("zur basel", SearchOptions::default()).is_empty());
}

#[test]
fn whole_words_skip_words_inside_words() {
    assert_eq!(rows("cat", SearchOptions::default()), [1, 2]);
    assert_eq!(rows("cat", SearchOptions::default().whole_words(true)), [1]);
}

#[test]
fn exact_case_counts_case_and_accents() {
    let exact = SearchOptions::default().exact_case(true);
    assert_eq!(rows("zurich", exact), [1]);
    assert_eq!(rows("Zürich", exact), [0]);
    assert_eq!(rows("zurich", SearchOptions::default()), [0, 1, 2]);
}

#[test]
fn regular_expressions() {
    let regex = SearchOptions::default().regex(true);
    assert_eq!(rows("^z.*h$", regex), [0, 1, 2]);
    assert_eq!(rows("^z.*h$", regex.exact_case(true)), [1]);
    assert_eq!(rows("^cat", regex.whole_words(true)), [1]);
    assert!(rows("(", regex).is_empty());
    assert!(search_problem("(", &regex).is_some());
    assert!(search_problem("(", &SearchOptions::default()).is_none());
    assert!(search_problem(&"a".repeat(10_000), &regex).is_some());
    assert_eq!(rows("", regex), [0, 1, 2]);
}

#[test]
fn options_save_with_the_query_and_stay_out_while_default() {
    use grid_core::ViewQuery;
    let plain = ViewQuery { search: "a".into(), ..ViewQuery::default() };
    let json = serde_json::to_string(&plain).unwrap();
    assert!(!json.contains("search_options"), "{json}");
    let set = ViewQuery {
        search_options: SearchOptions::default().regex(true).whole_words(true),
        ..plain
    };
    let json = serde_json::to_string(&set).unwrap();
    let loaded: ViewQuery = serde_json::from_str(&json).unwrap();
    assert_eq!(loaded, set);
    let old: ViewQuery = serde_json::from_str(r#"{"search":"x"}"#).unwrap();
    assert!(old.search_options.is_default());
}
