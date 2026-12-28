// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A Rust row type as a grid's schema and rows.

use grid_core::{ColumnId, ColumnSpec, ColumnType, GridRow, Rule, SourceError, Table, Value};
use grid_derive::GridRow;

#[derive(GridRow, Debug, PartialEq, Clone)]
struct Task {
    title: String,
    #[grid(id = "due_in", title = "Due in days", width = 6.0)]
    days: Option<i32>,
    done: bool,
    #[grid(read_only, hide)]
    cost: f64,
    #[grid(choices("low", "high"))]
    level: Option<String>,
    #[grid(multi, choices("a", "b", "c"))]
    tags: Vec<String>,
}

fn task(title: &str) -> Task {
    Task {
        title: title.into(),
        days: Some(3),
        done: false,
        cost: 1.5,
        level: Some("high".into()),
        tags: vec!["c".into(), "a".into()],
    }
}

#[test]
fn fields_become_columns() {
    let specs = Task::columns();
    let ids: Vec<&str> = specs.iter().map(|spec| spec.id.as_str()).collect();
    assert_eq!(ids, ["title", "due_in", "done", "cost", "level", "tags"]);
    assert_eq!(specs[0].title, "Title");
    assert_eq!(specs[1].title, "Due in days");
    let types: Vec<ColumnType> = specs.iter().map(|spec| spec.ty).collect();
    assert_eq!(
        types,
        [
            ColumnType::Text,
            ColumnType::Int,
            ColumnType::Bool,
            ColumnType::Float,
            ColumnType::Choice,
            ColumnType::Choices,
        ]
    );
    assert_eq!(
        specs[1].start_width(),
        ColumnSpec::new("x", "x", ColumnType::Int).width(6.0).start_width()
    );
    assert!(!specs[3].editable);
    assert_eq!(specs[4].choices, ["low", "high"]);
    // Only fields that cannot be empty are required.
    let required: Vec<bool> =
        specs.iter().map(|spec| spec.rules.contains(&Rule::Required)).collect();
    assert_eq!(required, [false, false, true, true, false, false]);
    assert_eq!(Task::hidden(), vec![ColumnId::new("cost")]);
}

#[test]
fn rows_go_into_a_table_and_come_back() {
    let rows = vec![task("one"), Task { days: None, level: None, tags: Vec::new(), ..task("two") }];
    let table = Table::from_rows(&rows).unwrap_or_else(|error| unreachable!("{error}"));
    assert_eq!(table.len(), 2);
    assert_eq!(table.row(0)[4], Value::Choice(1));
    assert_eq!(table.row(0)[5], Value::Choices(vec![2, 0]));
    assert_eq!(table.row(1)[1], Value::Null);
    let back: Vec<Option<Task>> = table.rows_as::<Task>().into_iter().map(|(_, row)| row).collect();
    assert_eq!(back, rows.into_iter().map(Some).collect::<Vec<_>>());
}

#[test]
fn no_rows_is_a_table_with_its_columns() {
    let table = Table::from_rows::<Task>(&[]).unwrap_or_else(|error| unreachable!("{error}"));
    assert_eq!((table.len(), table.specs().len()), (0, 6));
}

#[test]
fn a_row_the_table_refuses_is_named() {
    let big = "x".repeat((1 << 20) + 1);
    let rows = [task("fine"), task(&big)];
    let error = Table::from_rows(&rows).err().unwrap_or_else(|| unreachable!());
    assert_eq!(error.row, Some(1));
    assert_eq!(error.error, SourceError::Limit("cell size"));
    assert!(error.to_string().starts_with("row 1: "));
    // A label the column does not have is refused too.
    let odd = Task { level: Some("medium".into()), ..task("odd") };
    let error = Table::from_rows(&[odd]).err().unwrap_or_else(|| unreachable!());
    assert_eq!(error.row, Some(0));
}

/// A row type with more columns than a table holds.
struct Wide;

impl GridRow for Wide {
    fn columns() -> Vec<ColumnSpec> {
        (0..2_001).map(|at| ColumnSpec::new(&format!("c{at}"), "C", ColumnType::Int)).collect()
    }
    fn values(&self) -> Vec<Value> {
        Vec::new()
    }
    fn from_values(_: &[Value]) -> Option<Self> {
        Some(Wide)
    }
}

#[test]
fn more_columns_than_the_limit_are_refused() {
    let error = Table::from_rows::<Wide>(&[]).err().unwrap_or_else(|| unreachable!());
    assert_eq!(error.row, None);
    assert_eq!(error.error, SourceError::Limit("columns"));
}
