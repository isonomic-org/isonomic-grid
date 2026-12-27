// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A query that can be stopped, a query checked without running it,
//! and a source whose table a query elsewhere reads as it was.

use std::rc::Rc;

use grid_core::*;
use grid_query::{Cancel, MemorySource, Stage, check, execute, execute_until};

fn table() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
        ColumnSpec::new("parent", "Parent", ColumnType::Ref),
    ]);
    for at in 0..200i64 {
        let n = if at % 7 == 0 { Value::Null } else { Value::Int((at * 37) % 50) };
        let parent = if at % 3 == 0 { Value::Null } else { Value::Ref((at / 3 + 1) as u64) };
        table.push(&[Value::text(&format!("row {}", at % 13)), n, parent]).unwrap();
    }
    table
}

fn sorted() -> ViewQuery {
    ViewQuery {
        sort: vec![
            SortKey::new("n", Direction::Descending),
            SortKey::new("name", Direction::Ascending),
        ],
        group_by: vec![ColumnId::new("name")],
        aggregates: vec![Aggregate::new("n", AggregateFn::Sum)],
        ..Default::default()
    }
}

#[test]
fn a_run_not_stopped_gives_what_execute_gives() {
    let table = table();
    let tree = ViewQuery {
        tree: Some(TreeSpec { parent: ColumnId::new("parent") }),
        search: "row 1".into(),
        ..Default::default()
    };
    for query in [sorted(), tree, ViewQuery::default()] {
        let run = execute_until(&table, &query, &Cancel::new()).unwrap().unwrap();
        assert_eq!(format!("{run:?}"), format!("{:?}", execute(&table, &query).unwrap()));
    }
}

#[test]
fn a_run_stopped_gives_nothing_and_a_refusal_before_it_still_comes() {
    let cancel = Cancel::new();
    let copy = cancel.clone();
    copy.cancel();
    assert!(cancel.is_cancelled());
    assert_eq!(execute_until(&table(), &sorted(), &cancel), Ok(None));
    let pivot = ViewQuery { pivot: Some(PivotSpec::default()), ..Default::default() };
    assert!(execute_until(&table(), &pivot, &cancel).is_err());
}

#[test]
fn a_run_says_its_stage_and_how_much_is_done() {
    let cancel = Cancel::new();
    assert_eq!(cancel.progress(), None, "nothing before the work starts");
    execute_until(&table(), &sorted(), &cancel).unwrap().unwrap();
    let done = cancel.progress().expect("progress once it ran");
    assert_eq!(done.stage, Stage::Arranging);
    assert!((0.79..1.0).contains(&done.done), "{done:?}");
    assert_eq!(Stage::Sorting.label(), "Sorting");

    // A run stopped before it starts its first stage says no more
    // than that stage.
    let stopped = Cancel::new();
    stopped.cancel();
    execute_until(&table(), &sorted(), &stopped).unwrap();
    let at = stopped.progress().unwrap();
    assert_eq!((at.stage, at.done), (Stage::Filtering, 0.0));
}

#[test]
fn a_check_refuses_what_execute_refuses_and_nothing_else() {
    let table = table();
    let deep = (0..=limits::MAX_FILTER_DEPTH)
        .fold(Filter::IsNull { column: ColumnId::new("n") }, |inner, _| {
            Filter::Not(Box::new(inner))
        });
    let queries = [
        sorted(),
        ViewQuery {
            sort: vec![SortKey::new("missing", Direction::Ascending)],
            ..Default::default()
        },
        ViewQuery { group_by: vec![ColumnId::new("missing")], ..Default::default() },
        ViewQuery {
            aggregates: vec![Aggregate::new("missing", AggregateFn::Max)],
            ..Default::default()
        },
        ViewQuery {
            search: "x".into(),
            columns: vec![ColumnId::new("missing")],
            ..Default::default()
        },
        ViewQuery { filter: Some(deep), ..Default::default() },
        ViewQuery { tree: Some(TreeSpec { parent: ColumnId::new("name") }), ..Default::default() },
        ViewQuery {
            tree: Some(TreeSpec { parent: ColumnId::new("parent") }),
            group_by: vec![ColumnId::new("name")],
            ..Default::default()
        },
        ViewQuery { pivot: Some(PivotSpec::default()), ..Default::default() },
    ];
    for query in queries {
        assert_eq!(check(&table, &query), execute(&table, &query).map(drop), "{query:?}");
    }
}

#[test]
fn a_snapshot_stays_as_it_was_and_a_stale_result_is_not_kept() {
    let mut source = MemorySource::new(table());
    let query = sorted();
    let snapshot = source.snapshot();
    let worked_out = Rc::new(execute(&snapshot, &query).unwrap());
    assert!(source.cached(&query).is_none());
    assert!(source.keep(snapshot.version(), &query, worked_out.clone()));
    assert!(Rc::ptr_eq(&source.cached(&query).unwrap(), &worked_out));
    assert!(Rc::ptr_eq(&source.view(&query).unwrap(), &worked_out));
    let first = snapshot.row_id(0).unwrap();
    let edit = Edit::SetCell { row: first, column: ColumnId::new("n"), value: Value::Int(99) };
    source.apply(&[edit]).unwrap();
    // The edit went to a copy; the snapshot is as it was.
    assert_eq!(snapshot.get(0, 1), Value::Null);
    assert_eq!(source.table().get(0, 1), Value::Int(99));
    assert!(source.cached(&query).is_none());
    assert!(!source.keep(snapshot.version(), &query, worked_out));
    let fresh = source.view(&query).unwrap();
    assert_eq!(*fresh, execute(source.table(), &query).unwrap());
}
