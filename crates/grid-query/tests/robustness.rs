// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Hostile input to the source contract: pages, IDs and schemas a
//! host or another party may send. None of it may panic. Cases that
//! do today are ignored with the finding they belong to.

use grid_core::*;
use grid_query::*;

fn col(name: &str) -> ColumnId {
    ColumnId::new(name)
}

fn source(rows: i64) -> MemorySource {
    let mut table = Table::new(vec![
        ColumnSpec::new("n", "N", ColumnType::Int),
        ColumnSpec::new("g", "G", ColumnType::Text),
    ]);
    for n in 0..rows {
        table.push(&[Value::Int(n), Value::text(["a", "b"][n as usize % 2])]).unwrap();
    }
    MemorySource::new(table)
}

fn fetch(source: &mut MemorySource, page: PageRequest) -> Result<Page, SourceError> {
    source.fetch(&FetchRequest { query: ViewQuery::default(), group_path: vec![], page })
}

#[test]
fn pages_past_the_end_are_empty_not_errors() {
    let mut source = source(10);
    let page = fetch(&mut source, PageRequest::Range(8..1_000)).unwrap();
    assert_eq!(page.rows.len(), 2);
    assert_eq!(page.count, Count::Exact(10));
    let page = fetch(&mut source, PageRequest::Range(50..60)).unwrap();
    assert!(page.rows.is_empty());
    let first = source.table().row_id(0).unwrap();
    let page = fetch(&mut source, PageRequest::Before { row: first, limit: usize::MAX }).unwrap();
    assert!(page.rows.is_empty());
    let gone = fetch(&mut source, PageRequest::After { row: RowId(999), limit: 3 });
    assert_eq!(gone, Err(SourceError::UnknownRow(RowId(999))));
}

#[test]
fn a_reversed_range_is_empty() {
    let mut source = source(10);
    let (start, end) = (5, 2);
    let page = fetch(&mut source, PageRequest::Range(start..end));
    assert!(page.map(|page| page.rows.is_empty()).unwrap_or(true));
}

#[test]
fn an_unbounded_page_after_a_row_runs_to_the_end() {
    let mut source = source(10);
    let first = source.table().row_id(0).unwrap();
    let page = fetch(&mut source, PageRequest::After { row: first, limit: usize::MAX }).unwrap();
    assert_eq!(page.rows.len(), 9);
}

#[test]
fn group_paths_deeper_or_unknown_are_refused_or_empty() {
    let mut source = source(10);
    let query = ViewQuery { group_by: vec![col("g")], ..ViewQuery::default() };
    let request = |group_path| FetchRequest {
        query: query.clone(),
        group_path,
        page: PageRequest::Range(0..100),
    };
    let top = source.fetch(&request(vec![])).unwrap();
    assert_eq!(top.rows.len(), 2);
    let inside = source.fetch(&request(vec![Value::text("a")])).unwrap();
    assert_eq!(inside.rows.len(), 5);
    let nowhere = source.fetch(&request(vec![Value::text("zz")])).unwrap();
    assert!(nowhere.rows.is_empty());
    assert!(source.fetch(&request(vec![Value::text("a"), Value::Null])).is_err());
}

#[test]
fn the_largest_row_id_does_not_break_inserts() {
    let mut source = source(3);
    let restored = Edit::RestoreRow { row: RowId(u64::MAX), values: vec![], before: None };
    let _ = source.apply(&[restored]);
    let _ = source.apply(&[Edit::insert(vec![]), Edit::insert(vec![])]);
    let ids = source.table().row_ids();
    let unique: std::collections::HashSet<_> = ids.iter().collect();
    assert_eq!(unique.len(), ids.len(), "row IDs stay unique");
}

#[test]
fn restoring_the_largest_row_id_on_a_table_does_not_panic() {
    let mut table = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
    let _ = table.restore(RowId(u64::MAX), &[]);
    let _ = table.push(&[]);
}

#[test]
fn bad_queries_are_errors_not_panics() {
    let mut source = source(10);
    let unknown = || col("nope");
    let queries = [
        ViewQuery { columns: vec![unknown()], search: "a".into(), ..ViewQuery::default() },
        ViewQuery {
            sort: vec![SortKey { column: unknown(), direction: Direction::Ascending }],
            ..ViewQuery::default()
        },
        ViewQuery { group_by: vec![unknown()], ..ViewQuery::default() },
        ViewQuery {
            aggregates: vec![Aggregate { column: unknown(), function: AggregateFn::Sum }],
            ..ViewQuery::default()
        },
        ViewQuery { filter: Some(Filter::IsNull { column: unknown() }), ..ViewQuery::default() },
    ];
    for query in queries {
        assert_eq!(source.view(&query), Err(SourceError::UnknownColumn), "{query:?}");
    }
    // Values of the wrong type in a filter keep nothing, and no panic.
    for value in [
        Value::text("1"),
        Value::Bytes(vec![1u8, 2].into()),
        Value::Choices(vec![1]),
        Value::Json("{}".into()),
        Value::Float(f64::NAN),
        Value::Decimal(Decimal { mantissa: i128::MAX, scale: 255 }),
    ] {
        for compare in [Compare::Eq, Compare::Lt, Compare::Contains] {
            let filter = Filter::Is { column: col("n"), compare, value: value.clone() };
            let query = ViewQuery { filter: Some(filter), ..ViewQuery::default() };
            assert!(source.view(&query).is_ok());
        }
    }
}

#[test]
fn edits_out_of_range_are_refused_whole() {
    let mut source = source(5);
    let before: Vec<_> = (0..5).map(|row| source.table().row(row)).collect();
    let first = source.table().row_id(0).unwrap();
    let batches = [
        vec![Edit::insert(vec![Value::Null; 3])],
        vec![Edit::SetCell { row: first, column: col("n"), value: Value::Float(1.0) }],
        vec![Edit::MoveRow { row: RowId(12_345), before: None }],
        vec![Edit::DeleteRow { row: first }, Edit::DeleteRow { row: first }],
        vec![Edit::RestoreRow { row: first, values: vec![], before: None }],
        vec![
            Edit::insert(vec![Value::Int(1)]),
            Edit::SetCell { row: first, column: col("g"), value: Value::Int(1) },
        ],
    ];
    for batch in batches {
        assert!(source.apply(&batch).is_err(), "{batch:?}");
        let now: Vec<_> = (0..source.table().len()).map(|row| source.table().row(row)).collect();
        assert_eq!(now, before);
    }
}

#[test]
fn the_row_limit_holds_for_every_way_rows_are_added() {
    let limits = Limits { rows: 4, ..Limits::default() };
    let mut table = Table::with_limits(vec![ColumnSpec::new("n", "N", ColumnType::Int)], limits);
    for n in 0..4 {
        table.push(&[Value::Int(n)]).unwrap();
    }
    let mut source = MemorySource::new(table);
    assert_eq!(source.apply(&[Edit::insert(vec![])]), Err(SourceError::Limit("rows")));
    let first = source.table().row_id(0);
    let middle = Edit::InsertRow { values: vec![], before: first };
    assert_eq!(source.apply(&[middle]), Err(SourceError::Limit("rows")));
    let gone = Edit::RestoreRow { row: RowId(77), values: vec![], before: None };
    assert_eq!(source.apply(&[gone]), Err(SourceError::Limit("rows")));
    assert_eq!(source.table().len(), 4);
}

#[test]
fn a_cell_past_the_size_limit_is_refused() {
    let limits = Limits { cell_bytes: 8, ..Limits::default() };
    let mut table = Table::with_limits(vec![ColumnSpec::new("s", "S", ColumnType::Text)], limits);
    assert_eq!(table.push(&[Value::text("123456789")]), Err(SourceError::Limit("cell size")));
    let id = table.push(&[Value::text("12345678")]).unwrap();
    assert!(table.set(id, 0, &Value::text("é234567")).is_ok());
    assert!(table.set(id, 0, &Value::text("éé345678")).is_err());
}

#[test]
fn a_schema_with_a_repeated_column_id_is_refused_or_renamed() {
    let table = Table::new(vec![
        ColumnSpec::new("a", "First", ColumnType::Int),
        ColumnSpec::new("a", "Second", ColumnType::Text),
    ]);
    let ids: std::collections::HashSet<_> = table.specs().iter().map(|spec| &spec.id).collect();
    assert_eq!(ids.len(), table.specs().len());
    assert_eq!(table.specs()[1].id, ColumnId::new("a 2"));
    assert_eq!(table.column_index(&ColumnId::new("a 2")), Some(1));
}

#[test]
fn a_renamed_column_id_misses_every_declared_id() {
    let table = Table::new(vec![
        ColumnSpec::new("a", "First", ColumnType::Int),
        ColumnSpec::new("a", "Second", ColumnType::Text),
        ColumnSpec::new("a 2", "Third", ColumnType::Text),
        ColumnSpec::new("a", "Fourth", ColumnType::Text),
    ]);
    let ids: Vec<_> = table.specs().iter().map(|spec| spec.id.as_str().to_owned()).collect();
    assert_eq!(ids, ["a", "a 3", "a 2", "a 4"]);
}

#[test]
fn a_repeated_column_id_can_be_sorted_and_filtered_by_its_new_id() {
    let mut table = Table::new(vec![
        ColumnSpec::new("a", "First", ColumnType::Int),
        ColumnSpec::new("a", "Second", ColumnType::Int),
    ]);
    for (x, y) in [(1, 30), (2, 10), (3, 20)] {
        table.push(&[Value::Int(x), Value::Int(y)]).unwrap();
    }
    let second = ColumnId::new("a 2");
    let query = ViewQuery {
        sort: vec![SortKey { column: second.clone(), direction: Direction::Ascending }],
        ..ViewQuery::default()
    };
    let result = execute(&table, &query).unwrap();
    let firsts: Vec<_> = result
        .rows
        .iter()
        .filter_map(|row| {
            if let ViewRow::Data { row, .. } = row {
                Some(table.get(*row as usize, 0))
            } else {
                None
            }
        })
        .collect();
    assert_eq!(firsts, [Value::Int(2), Value::Int(3), Value::Int(1)]);
}

#[test]
fn forty_thousand_listed_groups_open_in_one_query() {
    let groups = 40_000;
    let mut table = Table::new(vec![
        ColumnSpec::new("g", "G", ColumnType::Int),
        ColumnSpec::new("x", "X", ColumnType::Float),
    ]);
    for row in 0..groups * 2 {
        let x = if row % 1_000 == 0 { f64::NAN } else { (row % 3) as f64 };
        table.push(&[Value::Int((row % groups) as i64), Value::Float(x)]).unwrap();
    }
    // First every group listed open; then every group open but the
    // not-a-number ones under each tenth.
    let open: Vec<Vec<Value>> = (0..groups).map(|group| vec![Value::Int(group as i64)]).collect();
    let closed =
        (0..groups).step_by(10).map(|g| vec![Value::Int(g as i64), Value::Float(f64::NAN)]);
    let query = ViewQuery {
        group_by: vec![col("g")],
        expanded: Expansion::Only(open),
        ..ViewQuery::default()
    };
    let result = execute(&table, &query).unwrap();
    assert_eq!(result.rows.len(), groups * 3);
    let query = ViewQuery {
        group_by: vec![col("g"), col("x")],
        expanded: Expansion::AllExcept(closed.collect()),
        ..ViewQuery::default()
    };
    let result = execute(&table, &query).unwrap();
    let shut = result.rows.iter().filter(|row| matches!(row, ViewRow::Group { open: false, .. }));
    // Rows 0, 1,000, ... are the not-a-numbers; two by two they fall
    // in groups 0, 1,000, ..., all of them tenths, each a group of
    // not-a-numbers that is closed.
    assert_eq!(shut.count(), groups / 1_000);
}
