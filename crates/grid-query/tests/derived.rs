// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Columns whose cells a registered function derives from the row.

use std::sync::atomic::{AtomicUsize, Ordering};

use grid_core::*;
use grid_query::*;

fn full_name(inputs: &[Value]) -> Value {
    let part = |at: usize| inputs.get(at).and_then(Value::as_str).unwrap_or("");
    let name = format!("{} {}", part(0), part(1));
    Value::text(name.trim())
}

fn surname_key(inputs: &[Value]) -> Value {
    inputs
        .first()
        .and_then(Value::as_str)
        .map_or(Value::Null, |name| Value::text(name.rsplit(' ').next().unwrap_or(name)))
}

fn text_for_a_number(_: &[Value]) -> Value {
    Value::text("not a number")
}

fn people() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("first", "First", ColumnType::Text),
        ColumnSpec::new("last", "Last", ColumnType::Text),
        ColumnSpec::new("full", "Full name", ColumnType::Text)
            .derived("app.full", &["first", "last"]),
    ]);
    let entry = DerivedEntry::new("Full name", ColumnType::Text, full_name);
    assert!(table.register_derived("app.full", entry).is_ok());
    for (first, last) in [("Ada", "Lovelace"), ("Alan", "Turing"), ("Grace", "Hopper")] {
        table.push(&[Value::text(first), Value::text(last)]).ok();
    }
    table
}

fn order(table: &Table, query: &ViewQuery, column: usize) -> Vec<String> {
    let result = execute(table, query).unwrap_or_default();
    result
        .rows
        .iter()
        .filter_map(|row| match row {
            ViewRow::Data { row, .. } => {
                Some(table.get(*row as usize, column).as_str().unwrap_or("").to_owned())
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_derived_full_name_reads_both_names() {
    let table = people();
    assert_eq!(table.get(0, 2), Value::text("Ada Lovelace"));
    assert!(!table.derive_failed(0, 2));
    assert!(!table.specs()[2].editable);
}

#[test]
fn a_value_of_the_wrong_type_is_an_error_not_a_panic() {
    let mut table = Table::new(vec![
        ColumnSpec::new("n", "N", ColumnType::Int),
        ColumnSpec::new("twice", "Twice", ColumnType::Float).derived("app.bad", &["n"]),
    ]);
    let entry = DerivedEntry::new("Bad", ColumnType::Float, text_for_a_number);
    assert!(table.register_derived("app.bad", entry).is_ok());
    table.push(&[Value::Int(2)]).ok();
    assert_eq!(table.get(0, 1), Value::Null);
    assert!(table.derive_failed(0, 1));
}

#[test]
fn a_derived_value_used_only_to_sort_leaves_the_shown_value() {
    let mut table = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text).sort_by("key"),
        ColumnSpec::new("key", "Key", ColumnType::Text).derived("app.surname", &["name"]),
    ]);
    let entry = DerivedEntry::new("Surname", ColumnType::Text, surname_key);
    assert!(table.register_derived("app.surname", entry).is_ok());
    for name in ["Grace Hopper", "Ada Lovelace", "Alan Turing", "Barbara Liskov"] {
        table.push(&[Value::text(name)]).ok();
    }
    let query =
        ViewQuery { sort: vec![SortKey::new("name", Direction::Ascending)], ..Default::default() };
    let shown = order(&table, &query, 0);
    assert_eq!(shown, ["Grace Hopper", "Barbara Liskov", "Ada Lovelace", "Alan Turing"]);
    // The same order as a stored column of the same values gives.
    let mut stored = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text).sort_by("key"),
        ColumnSpec::new("key", "Key", ColumnType::Text),
    ]);
    for row in 0..table.len() {
        stored.push(&table.row(row)).ok();
    }
    assert_eq!(order(&stored, &query, 0), shown);
}

static CALLS: AtomicUsize = AtomicUsize::new(0);

fn counted(inputs: &[Value]) -> Value {
    CALLS.fetch_add(1, Ordering::Relaxed);
    full_name(inputs)
}

#[test]
fn an_edit_derives_again_only_its_row_and_only_for_an_input() {
    let mut table = Table::new(vec![
        ColumnSpec::new("first", "First", ColumnType::Text),
        ColumnSpec::new("last", "Last", ColumnType::Text),
        ColumnSpec::new("note", "Note", ColumnType::Text),
        ColumnSpec::new("full", "Full", ColumnType::Text)
            .derived("app.counted", &["first", "last"]),
    ]);
    let entry = DerivedEntry::new("Counted", ColumnType::Text, counted);
    assert!(table.register_derived("app.counted", entry).is_ok());
    let ids: Vec<RowId> = (0..100)
        .filter_map(|n| table.push(&[Value::text(&format!("p{n}")), Value::text("x")]).ok())
        .collect();
    let before = CALLS.load(Ordering::Relaxed);
    table.set(ids[7], 0, &Value::text("Ada")).ok();
    assert_eq!(CALLS.load(Ordering::Relaxed), before + 1);
    assert_eq!(table.get(7, 3), Value::text("Ada x"));
    table.set(ids[7], 2, &Value::text("a note")).ok();
    assert_eq!(CALLS.load(Ordering::Relaxed), before + 1);
    // A derived cell is not set by hand.
    assert!(table.set(ids[7], 3, &Value::text("typed")).is_err());
}

#[test]
fn an_unregistered_derivation_fails_its_cells_and_refuses_a_sort() {
    let mut table = Table::new(vec![
        ColumnSpec::new("first", "First", ColumnType::Text),
        ColumnSpec::new("last", "Last", ColumnType::Text),
        ColumnSpec::new("full", "Full", ColumnType::Text).derived("app.full", &["first", "last"]),
    ]);
    table.push(&[Value::text("Ada"), Value::text("Lovelace")]).ok();
    assert!(table.derive_failed(0, 2));
    assert!(!table.can_sort_by(&ColumnId::new("full")));
    let query =
        ViewQuery { sort: vec![SortKey::new("full", Direction::Ascending)], ..Default::default() };
    assert!(check(&table, &query).is_err());
    // Registering it later derives what is there.
    let entry = DerivedEntry::new("Full name", ColumnType::Text, full_name);
    assert!(table.register_derived("app.full", entry).is_ok());
    assert_eq!(table.get(0, 2), Value::text("Ada Lovelace"));
    assert!(check(&table, &query).is_ok());
}

#[test]
fn rows_added_in_a_batch_are_derived() {
    let mut table = people();
    let edit = Edit::InsertRow {
        values: vec![Value::text("Barbara"), Value::text("Liskov"), Value::Null],
        before: table.row_id(0),
    };
    assert!(table.restructure(&[edit]).is_ok());
    assert_eq!(table.get(0, 2), Value::text("Barbara Liskov"));
}

#[test]
fn a_cached_sort_on_a_derived_column_sees_an_edit_to_its_input() {
    let mut source = MemorySource::new(people());
    let query =
        ViewQuery { sort: vec![SortKey::new("full", Direction::Ascending)], ..Default::default() };
    let firsts = |source: &mut MemorySource| -> Vec<String> {
        let result = source.view(&query).map(|r| (*r).clone()).unwrap_or_default();
        result
            .rows
            .iter()
            .filter_map(|row| match row {
                ViewRow::Data { row, .. } => {
                    Some(source.table().get(*row as usize, 0).as_str().unwrap_or("").to_owned())
                }
                _ => None,
            })
            .collect()
    };
    assert_eq!(firsts(&mut source), ["Ada", "Alan", "Grace"]);
    let id = source.table().row_id(0).unwrap_or(RowId(0));
    let edit = Edit::SetCell { row: id, column: ColumnId::new("first"), value: Value::text("Zed") };
    assert!(source.apply(&[edit]).is_ok());
    assert_eq!(firsts(&mut source), ["Alan", "Grace", "Zed"]);
}

#[test]
fn a_derived_column_added_later_derives_the_rows_there() {
    let mut table = people();
    let spec =
        ColumnSpec::new("again", "Again", ColumnType::Text).derived("app.full", &["last", "first"]);
    assert_eq!(table.add_column(spec, None, &[]), Ok(3));
    assert_eq!(table.get(1, 3), Value::text("Turing Alan"));
    // Deleting an input derives from what is left.
    assert!(table.delete_column(&ColumnId::new("first")).is_ok());
    assert_eq!(table.get(1, 2), Value::text("Turing"));
}
