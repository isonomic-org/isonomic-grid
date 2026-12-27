// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Schema operations against the in-memory source: adding, moving,
//! retyping and deleting columns, all or nothing, each undone by its
//! inverse through the same source.

use grid_core::*;
use grid_query::*;

fn col(id: &str) -> ColumnId {
    ColumnId::new(id)
}

fn source() -> MemorySource {
    let mut table = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Text),
    ]);
    for (name, n) in [("a", "1"), ("b", "x"), ("c", "3")] {
        table.push(&[Value::text(name), Value::text(n)]).unwrap();
    }
    MemorySource::new(table)
}

fn ids(source: &MemorySource) -> Vec<String> {
    source.table().specs().iter().map(|spec| spec.id.as_str().to_owned()).collect()
}

fn add(id: &str, before: Option<&str>) -> Edit {
    Edit::AddColumn {
        spec: Box::new(ColumnSpec::new(id, id, ColumnType::Int)),
        before: before.map(col),
        values: Vec::new(),
    }
}

#[test]
fn a_retype_preview_counts_what_converts_and_what_is_lost() {
    let mut source = source();
    assert!(source.capabilities().edit_columns);
    let spec = source.table().specs()[1].clone();
    let int = retyped_spec(&spec, ColumnType::Int);
    let preview = source.preview_retype(&col("n"), &int).unwrap();
    assert_eq!(preview, RetypePreview::new(2, 1, 0));
    assert_eq!(source.preview_retype(&col("gone"), &int), Err(SourceError::UnknownColumn));
}

#[test]
fn thirty_percent_unparsable_loses_three_hundred_of_a_thousand() {
    let mut table = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Text)]);
    for i in 0..1000 {
        let text = if i % 10 < 3 { format!("x{i}") } else { i.to_string() };
        table.push(&[Value::text(&text)]).unwrap();
    }
    let int = retyped_spec(&table.specs()[0], ColumnType::Int);
    assert_eq!(table.retype_preview(&col("n"), &int).unwrap(), RetypePreview::new(700, 300, 0));
}

#[test]
fn retyping_converts_and_undo_puts_back_every_value() {
    let mut source = source();
    let before: Vec<_> = (0..3).map(|row| source.table().get(row, 1)).collect();
    let edit = Edit::retype(&source.table().specs()[1], ColumnType::Int);
    let changes = source.apply(&[edit]).unwrap();
    assert_eq!(source.table().specs()[1].ty, ColumnType::Int);
    let after: Vec<_> = (0..3).map(|row| source.table().get(row, 1)).collect();
    assert_eq!(after, [Value::Int(1), Value::Null, Value::Int(3)]);
    source.apply(&Change::undo_all(&changes)).unwrap();
    assert_eq!(source.table().specs()[1].ty, ColumnType::Text);
    let back: Vec<_> = (0..3).map(|row| source.table().get(row, 1)).collect();
    assert_eq!(back, before);
}

#[test]
fn delete_then_undo_restores_the_column_with_its_values_after_other_edits() {
    let mut source = source();
    let rows = source.table().row_ids().to_vec();
    let deleted = source.apply(&[Edit::DeleteColumn { column: col("name") }]).unwrap();
    assert_eq!(ids(&source), ["n"]);
    // Other edits come between: a row goes and one is added.
    source.apply(&[Edit::DeleteRow { row: rows[1] }]).unwrap();
    source.apply(&[Edit::insert(vec![Value::text("9")])]).unwrap();
    source.apply(&Change::undo_all(&deleted)).unwrap();
    assert_eq!(ids(&source), ["name", "n"]);
    let table = source.table();
    assert_eq!(table.get(0, 0), Value::text("a"));
    assert_eq!(table.get(1, 0), Value::text("c"));
    assert_eq!(table.get(2, 0), Value::Null, "the new row had no name");
}

#[test]
fn add_and_move_columns_and_undo_them() {
    let mut source = source();
    let added = source.apply(&[add("k", Some("n"))]).unwrap();
    assert_eq!(ids(&source), ["name", "k", "n"]);
    assert_eq!(source.table().get(0, 1), Value::Null);
    let moved = source.apply(&[Edit::MoveColumn { column: col("name"), before: None }]).unwrap();
    assert_eq!(ids(&source), ["k", "n", "name"]);
    source.apply(&Change::undo_all(&moved)).unwrap();
    assert_eq!(ids(&source), ["name", "k", "n"]);
    source.apply(&Change::undo_all(&added)).unwrap();
    assert_eq!(ids(&source), ["name", "n"]);
    assert!(add("k", None).is_schema() && !add("k", None).is_structural());
}

#[test]
fn bad_schema_edits_are_refused_with_the_whole_batch() {
    let mut source = source();
    let bad = [
        add("n", None),
        Edit::DeleteColumn { column: col("gone") },
        Edit::MoveColumn { column: col("n"), before: Some(col("n")) },
        Edit::MoveColumn { column: col("n"), before: Some(col("gone")) },
        Edit::AddColumn {
            spec: Box::new(ColumnSpec::new("k", "K", ColumnType::Int)),
            before: None,
            values: vec![(RowId(1), Value::text("no"))],
        },
    ];
    for edit in bad {
        let version = source.table().version();
        assert!(source.apply(&[add("ok", None), edit.clone()]).is_err(), "{edit:?}");
        assert_eq!(ids(&source), ["name", "n"], "{edit:?}");
        assert!(source.table().version() >= version);
    }
    source.apply(&[Edit::DeleteColumn { column: col("n") }]).unwrap();
    let last = source.apply(&[Edit::DeleteColumn { column: col("name") }]);
    assert!(matches!(last, Err(SourceError::Refused(_))));
}

#[test]
fn a_column_past_the_limit_is_refused() {
    let limits = Limits { columns: 2, ..Limits::default() };
    let table = Table::with_limits(
        vec![
            ColumnSpec::new("a", "A", ColumnType::Int),
            ColumnSpec::new("b", "B", ColumnType::Int),
        ],
        limits,
    );
    let mut source = MemorySource::new(table);
    assert_eq!(source.apply(&[add("c", None)]), Err(SourceError::Limit("columns")));
    let mut wide = Table::new(
        (0..2000).map(|i| ColumnSpec::new(&format!("c{i}"), "C", ColumnType::Int)).collect(),
    );
    assert_eq!(
        wide.add_column(ColumnSpec::new("more", "More", ColumnType::Int), None, &[]),
        Err(SourceError::Limit("columns"))
    );
}

#[test]
fn queries_see_the_new_schema() {
    let mut source = source();
    let query = ViewQuery {
        sort: vec![SortKey { column: col("n"), direction: Direction::Ascending }],
        ..ViewQuery::default()
    };
    assert_eq!(source.view(&query).unwrap().rows.len(), 3);
    source.apply(&[Edit::retype(&source.table().specs()[1].clone(), ColumnType::Int)]).unwrap();
    assert_eq!(source.view(&query).unwrap().rows.len(), 3);
    source.apply(&[Edit::DeleteColumn { column: col("n") }]).unwrap();
    assert!(source.view(&query).is_err(), "a sort on a deleted column is refused");
}

#[test]
fn conversions_between_types() {
    let spec = |ty| ColumnSpec::new("c", "C", ty).choices(&["Red", "Blue"]);
    let to = |value: Value, from: ColumnType, to: ColumnType| {
        convert_value(&value, &spec(from), &spec(to))
    };
    use ColumnType::*;
    assert_eq!(to(Value::text("yes"), Text, Bool), Some(Value::Bool(true)));
    assert_eq!(
        to(Value::text("-1.50"), Text, Decimal),
        Some(Value::Decimal(grid_core::Decimal { mantissa: -150, scale: 2 }))
    );
    assert_eq!(
        to(Value::Decimal(grid_core::Decimal { mantissa: -5, scale: 2 }), Decimal, Text),
        Some(Value::text("-0.05"))
    );
    assert_eq!(to(Value::Float(2.0), Float, Int), Some(Value::Int(2)));
    assert_eq!(to(Value::Float(2.5), Float, Int), None);
    assert_eq!(to(Value::Float(f64::NAN), Float, Int), None);
    assert_eq!(to(Value::Int(3), Int, Float), Some(Value::Float(3.0)));
    assert_eq!(to(Value::text("Blue"), Text, Choice), Some(Value::Choice(1)));
    assert_eq!(to(Value::text("Red, Blue"), Text, Choices), Some(Value::Choices(vec![0, 1])));
    assert_eq!(to(Value::Choice(0), Choice, Text), Some(Value::text("Red")));
    // Dates write ISO text; durations still convert only to their own type.
    assert_eq!(to(Value::Date(3), Date, Text), Some(Value::text("1970-01-04")));
    assert_eq!(to(Value::Duration(3), Duration, Text), None);
    assert_eq!(to(Value::Null, Date, Text), Some(Value::Null));
    assert_eq!(to(Value::text(""), Text, Int), None);
}
