// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::cmp::Ordering;

use grid_core::{Column, ColumnSpec, ColumnType, RowId, Table, TextColumn, Value, compare};

fn names() -> Table {
    Table::new(vec![ColumnSpec::new("name", "Name", ColumnType::Text)])
}

fn text(table: &Table) -> &TextColumn {
    match table.column(0) {
        Some((_, Column::Text(text))) => text,
        _ => panic!("a text column"),
    }
}

/// The ranks agree with `compare` for every pair of rows that hold
/// text, and there is one rank per dictionary entry.
fn assert_ranks_match_compare(table: &Table) {
    let column = text(table);
    let ranks = column.ranks();
    assert_eq!(ranks.len(), column.dictionary().len());
    let mut seen = ranks.to_vec();
    seen.sort_unstable();
    assert!(
        seen.iter().enumerate().all(|(at, rank)| at == *rank as usize),
        "ranks are a permutation"
    );
    let rows: Vec<usize> = (0..table.len()).filter(|row| column.is_valid(*row)).collect();
    for a in &rows {
        for b in &rows {
            let by_rank =
                ranks[column.codes()[*a] as usize].cmp(&ranks[column.codes()[*b] as usize]);
            let by_value = compare(&table.get(*a, 0), &table.get(*b, 0));
            assert_eq!(by_rank, by_value, "{:?} against {:?}", table.get(*a, 0), table.get(*b, 0));
        }
    }
}

#[test]
fn ranks_follow_the_dictionary_through_edits() {
    let mut table = names();
    let ids: Vec<RowId> = ["pear", "Apple", "éclair", "apple", "Zebra", ""]
        .iter()
        .map(|name| table.push(&[Value::text(name)]).unwrap())
        .collect();
    assert_ranks_match_compare(&table);
    let before = text(&table).ranks();

    // A string the dictionary has not seen sorts into place.
    table.set(ids[0], 0, &Value::text("Banana")).unwrap();
    assert_ranks_match_compare(&table);
    assert_eq!(before.len() + 1, text(&table).ranks().len(), "an earlier snapshot is unchanged");

    // A string it has seen keeps its code and the cached order.
    let code = text(&table).code_of("pear").unwrap();
    let cached = text(&table).ranks();
    table.set(ids[1], 0, &Value::text("pear")).unwrap();
    assert_eq!(text(&table).code_of("pear"), Some(code));
    assert!(std::sync::Arc::ptr_eq(&cached, &text(&table).ranks()));
    assert_ranks_match_compare(&table);

    table.remove(ids[2]).unwrap();
    table.set(ids[3], 0, &Value::Null).unwrap();
    table.restore(ids[2], &[Value::text("Éclair")]).unwrap();
    table.push(&[Value::text("e\u{301}clair")]).unwrap();
    assert_ranks_match_compare(&table);
}

#[test]
fn strings_that_fold_alike_still_rank_apart() {
    let mut table = names();
    for name in ["résumé", "resume", "RESUME", "Résumé", "re\u{301}sume\u{301}"] {
        table.push(&[Value::text(name)]).unwrap();
    }
    let column = text(&table);
    let ranks = column.ranks();
    for a in 0..table.len() {
        for b in 0..table.len() {
            let same = ranks[column.codes()[a] as usize] == ranks[column.codes()[b] as usize];
            assert_eq!(same, a == b);
        }
    }
    assert_ranks_match_compare(&table);
}

#[test]
fn null_text_is_not_the_empty_string_or_the_first_entry() {
    let mut table = names();
    let null = table.push(&[]).unwrap();
    assert!(text(&table).dictionary().is_empty());
    assert!(text(&table).ranks().is_empty());
    assert_eq!(table.get(0, 0), Value::Null);

    let first = table.push(&[Value::text("first")]).unwrap();
    let empty = table.push(&[Value::text("")]).unwrap();
    assert_eq!(table.get(0, 0), Value::Null, "a null row does not turn into the first string");
    assert_eq!(table.get(2, 0), Value::text(""));
    assert_eq!(text(&table).validity(), [false, true, true]);
    assert_eq!(text(&table).code_of(""), Some(1));

    assert_eq!(table.set(first, 0, &Value::Null).unwrap(), Value::text("first"));
    assert_eq!(table.set(empty, 0, &Value::Null).unwrap(), Value::text(""));
    assert_eq!(table.set(null, 0, &Value::text("")).unwrap(), Value::Null);
    assert_eq!(table.row(0), [Value::text("")]);
    assert_eq!(table.row(1), [Value::Null]);
    assert_eq!(text(&table).dictionary().len(), 2, "a null adds no string");
}

#[test]
fn the_dictionary_holds_each_string_once_and_keeps_unused_ones() {
    let mut table = names();
    let ids: Vec<RowId> =
        (0..50).map(|n| table.push(&[Value::text(["x", "y"][n % 2])]).unwrap()).collect();
    assert_eq!(text(&table).dictionary().len(), 2);
    for id in &ids {
        table.remove(*id).unwrap();
    }
    assert!(text(&table).is_empty());
    assert_eq!(text(&table).code_of("x"), Some(0), "a string once held keeps its code");
    table.push(&[Value::text("y")]).unwrap();
    assert_eq!(text(&table).codes(), [1]);
    assert_eq!(text(&table).code_of("z"), None);
    assert_ranks_match_compare(&table);
}

#[test]
fn ranks_order_by_folded_form_then_bytes() {
    let mut table = names();
    for name in ["b", "B", "a", "ä", "A", "", " ", "10", "9"] {
        table.push(&[Value::text(name)]).unwrap();
    }
    let column = text(&table);
    let ranks = column.ranks();
    let mut sorted: Vec<&str> = column.dictionary().iter().map(|s| &**s).collect();
    sorted.sort_by_key(|s| ranks[column.code_of(s).unwrap() as usize]);
    assert_eq!(sorted, ["", " ", "10", "9", "A", "a", "ä", "B", "b"]);
    assert_eq!(compare(&Value::text("A"), &Value::text("a")), Ordering::Less);
}
