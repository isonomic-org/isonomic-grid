// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text cells: empty text and null, the painted cut, the whole value
//! in the editor and a copy, one dictionary entry for a repeated value
//! and the ends-with test; what assistive technology hears of a long
//! value and of null.

extern crate ui as gpui;

mod common;

use grid_core::limits::{MAX_PAINTED_CHARS, MAX_SPOKEN_CHARS};
use grid_core::{Column, ColumnId, ColumnSpec, ColumnType, Compare, Filter, Table, Value};
use grid_formats::parse_value;
use grid_gpui::{AccessibleRole, GridState};
use ui::{AppContext as _, TestAppContext};

fn words() -> ColumnSpec {
    ColumnSpec::new("t", "T", ColumnType::Text)
}

#[test]
fn empty_text_is_null_and_blank_text_is_a_value() {
    assert_eq!(parse_value("", &words()), Ok(Value::Null));
    assert_eq!(parse_value(" ", &words()), Ok(Value::text(" ")));
}

#[test]
fn a_million_rows_of_one_value_keep_one_dictionary_entry() {
    let mut table = Table::new(vec![words()]);
    let row = [Value::text("same")];
    for _ in 0..1_000_000 {
        table.push(&row).unwrap();
    }
    let Some((_, Column::Text(text))) = table.column(0) else { panic!("a text column") };
    assert_eq!(text.dictionary().len(), 1);
}

#[test]
fn a_long_value_paints_its_start_and_copies_whole() {
    let five_thousand = "abcde".repeat(1_000);
    let mebibyte = format!("x{}", "e\u{301}".repeat((1 << 20) / 3 - 1));
    let mut table = Table::new(vec![words()]);
    table.push(&[Value::text(&five_thousand)]).unwrap();
    table.push(&[Value::text(&mebibyte)]).unwrap();
    let mut cx = TestAppContext::single();
    let state = cx.new(|cx| GridState::new(table, cx));
    state.update(&mut cx, |state, _| {
        let shown = state.cell_text(0, 0);
        assert_eq!(shown.chars().count(), MAX_PAINTED_CHARS + 1);
        assert!(shown.ends_with('…'));
        assert_eq!(state.plain_text(0, 0).chars().count(), 5_000);
        // A letter and its accent are never painted apart.
        let shown = state.cell_text(1, 0);
        let kept = shown.trim_end_matches('…');
        assert!(kept.ends_with("e\u{301}") && kept.chars().count() == MAX_PAINTED_CHARS + 1);
        assert_eq!(state.plain_text(1, 0).len(), mebibyte.len());
    });
}

#[test]
fn ends_with_ignores_case_and_accents() {
    let mut table = Table::new(vec![words()]);
    for name in ["Zürich", "Munich", "zurich", "Basel"] {
        table.push(&[Value::text(name)]).unwrap();
    }
    table.push(&[Value::Null]).unwrap();
    let filter = Filter::Is {
        column: ColumnId::new("t"),
        compare: Compare::EndsWith,
        value: Value::text("RICH"),
    };
    let kept = grid_query::matching(&table, &filter).unwrap();
    let kept: Vec<usize> = (0..5).filter(|row| kept.get(*row)).collect();
    assert_eq!(kept, [0, 2]);
    let contains = Filter::Is {
        column: ColumnId::new("t"),
        compare: Compare::Contains,
        value: Value::text("ZUR"),
    };
    let kept = grid_query::matching(&table, &contains).unwrap();
    assert_eq!((0..5).filter(|row| kept.get(*row)).collect::<Vec<_>>(), [0, 2]);
}

#[ui::test]
fn assistive_technology_hears_past_the_painted_cut_up_to_a_cap(cx: &mut TestAppContext) {
    let long = "abcde".repeat(1_000);
    let accents = format!("x{}", "e\u{301}".repeat(MAX_SPOKEN_CHARS));
    let mut table = Table::new(vec![words()]);
    for value in [Value::text(&long), Value::Null, Value::text(""), Value::text(&accents)] {
        table.push(&[value]).unwrap();
    }
    let (view, cx) = common::open_table(cx, table);
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    common::settle(cx);
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let heard = |row: usize| {
        let node = nodes.iter().find(|n| n.role == AccessibleRole::Cell && n.row == Some(row));
        node.expect("a cell").value.clone()
    };
    let first = heard(0);
    assert_eq!(first.chars().count(), MAX_SPOKEN_CHARS + 1, "more than is painted");
    assert!(first.ends_with('…') && long.starts_with(first.trim_end_matches('…')));
    assert_eq!(heard(1), "empty", "null is heard as empty");
    assert_eq!(heard(2), "", "empty text is not null");
    // A letter and its accent are never cut apart.
    let kept = heard(3);
    assert!(kept.trim_end_matches('…').ends_with("e\u{301}"));
}
