// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The memory source's per-stage caches: which stages a change of the
//! query or an edit runs again, and that the result always equals a
//! full run.

use grid_core::{
    Aggregate, AggregateFn, ColumnId, ColumnSpec, ColumnType, Compare, DataSource, Direction, Edit,
    Expansion, Filter, SortKey, SourceError, Table, Value, ViewQuery,
};
use grid_query::{MemorySource, StageRuns, execute};

fn col(id: &str) -> ColumnId {
    ColumnId::new(id)
}

fn table(rows: i64) -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("team", "Team", ColumnType::Text),
        ColumnSpec::new("age", "Age", ColumnType::Int),
        ColumnSpec::new("score", "Score", ColumnType::Float),
        ColumnSpec::new("note", "Note", ColumnType::Text),
    ]);
    for i in 0..rows {
        let team = ["red", "blue", "green"][(i % 3) as usize];
        let values =
            [Value::text(team), Value::Int(i % 50), Value::Float(i as f64 / 2.0), Value::text("n")];
        table.push(&values).unwrap();
    }
    table
}

fn filtered() -> ViewQuery {
    ViewQuery {
        filter: Some(Filter::Is {
            column: col("age"),
            compare: Compare::Ge,
            value: Value::Int(10),
        }),
        sort: vec![SortKey::new("age", Direction::Ascending)],
        ..Default::default()
    }
}

fn runs(source: &MemorySource) -> (u64, u64, u64) {
    let StageRuns { filter, sort, flatten, .. } = source.stage_runs();
    (filter, sort, flatten)
}

fn check(source: &mut MemorySource, query: &ViewQuery) {
    let full = execute(source.table(), query).unwrap();
    assert_eq!(*source.view(query).unwrap(), full);
}

#[test]
fn a_new_sort_does_not_filter_again() {
    let mut source = MemorySource::new(table(30));
    let mut query = filtered();
    check(&mut source, &query);
    assert_eq!(runs(&source), (1, 1, 1));
    query.sort[0].direction = Direction::Descending;
    check(&mut source, &query);
    assert_eq!(runs(&source), (1, 2, 2));
    query.filter = None;
    check(&mut source, &query);
    assert_eq!(runs(&source), (2, 3, 3));
}

#[test]
fn a_new_expansion_runs_only_flatten() {
    let mut source = MemorySource::new(table(30));
    let mut query = ViewQuery {
        group_by: vec![col("team")],
        aggregates: vec![Aggregate::new("score", AggregateFn::Sum)],
        ..filtered()
    };
    check(&mut source, &query);
    query.expanded = Expansion::None;
    check(&mut source, &query);
    query.expanded = Expansion::Only(vec![vec![Value::text("red")]]);
    check(&mut source, &query);
    assert_eq!(runs(&source), (1, 1, 3));
}

#[test]
fn an_edit_runs_only_the_stages_that_read_its_column() {
    let mut source = MemorySource::new(table(30));
    let query =
        ViewQuery { aggregates: vec![Aggregate::new("score", AggregateFn::Sum)], ..filtered() };
    check(&mut source, &query);
    let row = source.table().row_id(3).unwrap();
    // A column no stage but the aggregates reads.
    source
        .apply(&[Edit::SetCell { row, column: col("score"), value: Value::Float(99.0) }])
        .unwrap();
    check(&mut source, &query);
    assert_eq!(runs(&source), (1, 1, 2));
    source.apply(&[Edit::SetCell { row, column: col("note"), value: Value::text("x") }]).unwrap();
    check(&mut source, &query);
    assert_eq!(runs(&source), (1, 1, 3));
    // The filtered and sorted column: both run again.
    source.apply(&[Edit::SetCell { row, column: col("age"), value: Value::Int(40) }]).unwrap();
    check(&mut source, &query);
    assert_eq!(runs(&source), (2, 2, 4));
    // A sort-only column: only the sort runs again.
    let by_score =
        ViewQuery { sort: vec![SortKey::new("score", Direction::Descending)], ..filtered() };
    check(&mut source, &by_score);
    assert_eq!(runs(&source), (2, 3, 5));
    source
        .apply(&[Edit::SetCell { row, column: col("score"), value: Value::Float(-1.0) }])
        .unwrap();
    check(&mut source, &by_score);
    assert_eq!(runs(&source), (2, 4, 6));
}

#[test]
fn rows_added_or_deleted_and_a_reset_run_everything() {
    let mut source = MemorySource::new(table(30));
    let query = filtered();
    check(&mut source, &query);
    source.apply(&[Edit::insert(vec![Value::text("red"), Value::Int(20)])]).unwrap();
    check(&mut source, &query);
    assert_eq!(runs(&source), (2, 2, 2));
    let row = source.table().row_id(0).unwrap();
    source.apply(&[Edit::DeleteRow { row }]).unwrap();
    check(&mut source, &query);
    assert_eq!(runs(&source), (3, 3, 3));
    source.clear_caches();
    check(&mut source, &query);
    assert_eq!(runs(&source), (4, 4, 4));
}

#[test]
fn a_search_reads_its_columns() {
    let mut source = MemorySource::new(table(30));
    let query = ViewQuery { search: "red".into(), columns: vec![col("team")], ..filtered() };
    check(&mut source, &query);
    let row = source.table().row_id(1).unwrap();
    source.apply(&[Edit::SetCell { row, column: col("note"), value: Value::text("red") }]).unwrap();
    check(&mut source, &query);
    assert_eq!(runs(&source).0, 1);
    source.apply(&[Edit::SetCell { row, column: col("team"), value: Value::text("red") }]).unwrap();
    check(&mut source, &query);
    assert_eq!(runs(&source).0, 2);
    // Searching every column: any cell change filters again.
    let every = ViewQuery { search: "red".into(), ..filtered() };
    check(&mut source, &every);
    source.apply(&[Edit::SetCell { row, column: col("note"), value: Value::text("x") }]).unwrap();
    check(&mut source, &every);
    assert_eq!(runs(&source).0, 4);
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[test]
fn random_edits_and_queries_match_a_full_run() {
    let mut source = MemorySource::new(table(200));
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    let teams = ["red", "blue", "green", "amber"];
    let mut query = ViewQuery {
        group_by: vec![col("team")],
        aggregates: vec![Aggregate::new("age", AggregateFn::Count)],
        ..filtered()
    };
    for step in 0..1_000u32 {
        let len = source.table().len();
        let at = (rng.next() as usize) % len.max(1);
        let row = source.table().row_id(at);
        let edit = match (rng.next() % 6, row) {
            (0, Some(row)) => Edit::SetCell {
                row,
                column: col("team"),
                value: Value::text(teams[(rng.next() % 4) as usize]),
            },
            (1, Some(row)) => Edit::SetCell {
                row,
                column: col("age"),
                value: Value::Int((rng.next() % 60) as i64),
            },
            (2, Some(row)) => Edit::SetCell {
                row,
                column: col("score"),
                value: Value::Float((rng.next() % 100) as f64),
            },
            (3, Some(row)) if len > 50 => Edit::DeleteRow { row },
            (4, _) => Edit::insert(vec![Value::text("blue"), Value::Int((rng.next() % 60) as i64)]),
            (_, Some(row)) => Edit::SetCell { row, column: col("note"), value: Value::text("y") },
            _ => continue,
        };
        source.apply(&[edit]).unwrap();
        if step.is_multiple_of(7) {
            query.sort = vec![SortKey::new(
                ["age", "score", "team"][(rng.next() % 3) as usize],
                if rng.next().is_multiple_of(2) {
                    Direction::Ascending
                } else {
                    Direction::Descending
                },
            )];
        }
        if step.is_multiple_of(11) {
            query.expanded =
                if rng.next().is_multiple_of(2) { Expansion::All } else { Expansion::None };
        }
        check(&mut source, &query);
    }
    let (filter, sort, flatten) = runs(&source);
    assert!(filter < flatten && sort < flatten, "{filter} {sort} {flatten}");
}

#[test]
fn a_batch_past_the_limit_is_refused_up_front() {
    let mut source = MemorySource::new(table(3));
    let row = source.table().row_id(0).unwrap();
    let set = Edit::SetCell { row, column: col("age"), value: Value::Int(7) };
    let edits = vec![set; grid_core::limits::MAX_BATCH_EDITS + 1];
    assert_eq!(source.apply(&edits), Err(SourceError::Limit("edits in one batch")));
    assert_eq!(source.table().get(0, 1), Value::Int(0));
    assert!(source.changes().is_empty());
}

#[test]
fn a_hundred_thousand_cell_sets_in_one_batch() {
    let mut source = MemorySource::new(table(1_000));
    let edits: Vec<Edit> = (0..100_000)
        .map(|i| {
            let row = source.table().row_id(i % 1_000).unwrap();
            Edit::SetCell { row, column: col("age"), value: Value::Int(i as i64) }
        })
        .collect();
    assert_eq!(source.apply(&edits).unwrap().len(), 100_000);
    assert_eq!(source.table().get(999, 1), Value::Int(99_999));
}

#[test]
fn insert_then_delete_in_one_batch_records_both() {
    let mut source = MemorySource::new(table(3));
    let changes = source.apply(&[Edit::insert(vec![Value::text("red")])]).unwrap();
    let grid_core::Change::Inserted { row } = changes[0] else { panic!("an insert") };
    source.apply(&[Edit::DeleteRow { row }]).unwrap();
    assert_eq!(source.table().len(), 3);
    assert_eq!(source.changes().len(), 2);
    let next = source.table().row_id(0).unwrap();
    let unknown = Edit::DeleteRow { row };
    assert_eq!(source.apply(&[unknown]), Err(SourceError::UnknownRow(row)));
    assert_eq!(source.table().row_id(0), Some(next));
    assert!(source.changes().is_empty());
}
