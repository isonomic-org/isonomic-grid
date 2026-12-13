// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cases for search: word by word, phrases, whole words, exact case
//! and regular expressions.

use grid_core::{ColumnSpec, ColumnType, SearchOptions, Table, Value, ViewQuery};

use super::{Case, Expect, Topic};

/// Cities and what they hold, in two text columns.
fn places() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("city", "City", ColumnType::Text),
        ColumnSpec::new("note", "Note", ColumnType::Text),
    ]);
    for (city, note) in [
        ("Zürich", "near Basel"),
        ("Basel", "a cat. on the Rhine"),
        ("zurich", "category"),
        ("New York", "York new"),
        ("Bern", ""),
    ] {
        let _ = table.push(&[Value::text(city), Value::text(note)]);
    }
    table
}

fn search(text: &str, options: SearchOptions) -> ViewQuery {
    ViewQuery { search: text.to_owned(), search_options: options, ..ViewQuery::default() }
}

/// The cases this file states.
pub fn cases() -> Vec<Case> {
    let rows = Expect::Rows;
    let case = |name, query, expect| Case {
        name,
        topic: Topic::TextSearch,
        table: places(),
        query,
        expect,
    };
    let plain = SearchOptions::default();
    let words = plain.words(true);
    vec![
        case(
            "search without words looks for the text whole",
            search("york new", plain),
            rows(vec![3]),
        ),
        case(
            "search without words finds no row for words apart",
            search("basel zur", plain),
            rows(vec![]),
        ),
        case(
            "search words may sit in different columns, in any order",
            search("basel zur", words),
            rows(vec![0]),
        ),
        case("a quoted phrase matches only whole", search("\"new york\"", words), rows(vec![3])),
        case("words without quotes match in any order", search("york new", plain), rows(vec![3])),
        case(
            "whole words do not match inside a word",
            search("cat", plain.whole_words(true)),
            rows(vec![1]),
        ),
        case(
            "exact case counts case and accents",
            search("zurich", plain.exact_case(true)),
            rows(vec![2]),
        ),
        case(
            "a regular expression ignores case and accents by default",
            search("^zur.*h$", plain.regex(true)),
            rows(vec![0, 2]),
        ),
        case(
            "a regular expression that does not compile keeps no rows",
            search("(", plain.regex(true)),
            rows(vec![]),
        ),
        case(
            "a regular expression matching empty text keeps every row",
            search("x*", plain.regex(true)),
            rows(vec![0, 1, 2, 3, 4]),
        ),
    ]
}
