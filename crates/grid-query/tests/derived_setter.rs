// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A derived column that takes edits through its derivation's setter:
//! the inputs are set, all or none, and undone as edits of them.

use grid_core::*;
use grid_query::*;

fn full_name(inputs: &[Value]) -> Value {
    let part = |at: usize| inputs.get(at).and_then(Value::as_str).unwrap_or("");
    Value::text(format!("{} {}", part(0), part(1)).trim())
}

/// "Ada Lovelace" to "Ada" and "Lovelace"; one word keeps the surname.
fn split_name(value: &Value, inputs: &[Value]) -> Option<Vec<Value>> {
    let text = value.as_str()?.trim();
    match text.split_once(' ') {
        Some((first, last)) => Some(vec![Value::text(first), Value::text(last.trim())]),
        None if !text.is_empty() => Some(vec![Value::text(text), inputs.get(1)?.clone()]),
        None => None,
    }
}

fn wrong_count(_: &Value, _: &[Value]) -> Option<Vec<Value>> {
    Some(vec![Value::text("only one")])
}

fn wrong_type(_: &Value, _: &[Value]) -> Option<Vec<Value>> {
    Some(vec![Value::Int(1), Value::Int(2)])
}

#[allow(clippy::panic)]
fn panics(_: &Value, _: &[Value]) -> Option<Vec<Value>> {
    panic!("a setter that fails")
}

fn people(set: Option<DeriveSetFn>, editable: bool) -> (MemorySource, RowId) {
    let mut table = Table::new(vec![
        ColumnSpec::new("first", "First", ColumnType::Text),
        ColumnSpec::new("last", "Last", ColumnType::Text),
        ColumnSpec::new("full", "Full name", ColumnType::Text)
            .derived("app.full", &["first", "last"])
            .read_only(!editable),
    ]);
    let mut entry = DerivedEntry::new("Full name", ColumnType::Text, full_name);
    if let Some(set) = set {
        entry = entry.with_setter(set);
    }
    table.register_derived("app.full", entry).unwrap();
    let ada = table.push(&[Value::text("Ada"), Value::text("Byron")]).unwrap();
    (MemorySource::new(table), ada)
}

fn full(row: RowId, text: &str) -> Edit {
    Edit::SetCell { row, column: ColumnId::new("full"), value: Value::text(text) }
}

fn cells(source: &MemorySource) -> Vec<Value> {
    source.table().row(0)
}

#[test]
fn a_value_set_on_the_derived_cell_sets_its_inputs_and_undoes_through_them() {
    let (mut source, ada) = people(Some(split_name), true);
    let changes = source.apply(&[full(ada, "Ada Lovelace")]).unwrap();
    assert_eq!(
        cells(&source),
        [Value::text("Ada"), Value::text("Lovelace"), Value::text("Ada Lovelace")]
    );
    // The change is the input's alone: the first name did not change.
    assert_eq!(changes.len(), 1);
    assert!(matches!(&changes[0], Change::Cell { column, .. } if column.as_str() == "last"));
    // Undo is the inverse of the input edits.
    let inverse: Vec<Edit> = changes.iter().rev().filter_map(Change::inverse).collect();
    source.apply(&inverse).unwrap();
    assert_eq!(cells(&source)[2], Value::text("Ada Byron"));
    // One word keeps the surname, through the inputs the setter reads.
    source.apply(&[full(ada, "Augusta")]).unwrap();
    assert_eq!(cells(&source)[2], Value::text("Augusta Byron"));
}

#[test]
fn a_derived_column_without_a_setter_or_read_only_refuses_edits() {
    for (set, editable) in [(None, true), (Some(split_name as DeriveSetFn), false)] {
        let (mut source, ada) = people(set, editable);
        assert!(source.apply(&[full(ada, "Ada Lovelace")]).is_err());
        assert_eq!(cells(&source)[2], Value::text("Ada Byron"));
    }
}

#[test]
fn a_setter_that_refuses_fails_or_gives_the_wrong_values_changes_nothing() {
    let setters: [DeriveSetFn; 4] = [split_name, wrong_count, wrong_type, panics];
    for set in setters {
        let (mut source, ada) = people(Some(set), true);
        // An empty name is refused by the first; the rest refuse any.
        let edit = full(ada, "");
        let before = cells(&source);
        assert!(source.apply(&[edit]).is_err(), "refused");
        assert_eq!(cells(&source), before, "nothing changed");
    }
    // A batch is all or nothing: a good edit before a refused one goes.
    let (mut source, ada) = people(Some(split_name), true);
    let first =
        Edit::SetCell { row: ada, column: ColumnId::new("first"), value: Value::text("A.") };
    assert!(source.apply(&[first, full(ada, "")]).is_err());
    assert_eq!(cells(&source)[0], Value::text("Ada"));
}
