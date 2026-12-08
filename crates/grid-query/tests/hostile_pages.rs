// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pages and row IDs a host or another party may send that once
//! panicked: a reversed range, an unbounded page after a row, and the
//! largest row ID.

use std::collections::HashSet;

use grid_core::*;
use grid_query::*;

fn source(rows: i64) -> MemorySource {
    let mut table = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
    for n in 0..rows {
        table.push(&[Value::Int(n)]).unwrap();
    }
    MemorySource::new(table)
}

fn fetch(source: &mut MemorySource, page: PageRequest) -> Result<Page, SourceError> {
    source.fetch(&FetchRequest { query: ViewQuery::default(), group_path: vec![], page })
}

fn unique(source: &MemorySource) -> bool {
    let ids = source.table().row_ids();
    ids.iter().collect::<HashSet<_>>().len() == ids.len()
}

#[test]
fn a_reversed_range_is_an_empty_page() {
    let mut source = source(10);
    let (start, end) = (5, 2);
    for range in [start..end, 20..3, 12..11] {
        let page = fetch(&mut source, PageRequest::Range(range)).unwrap();
        assert!(page.rows.is_empty());
        assert_eq!(page.count, Count::Exact(10));
    }
}

#[test]
fn an_unbounded_page_after_a_row_runs_to_the_end() {
    let mut source = source(10);
    let first = source.table().row_id(0).unwrap();
    for limit in [usize::MAX, usize::MAX - 1] {
        let page = fetch(&mut source, PageRequest::After { row: first, limit }).unwrap();
        assert_eq!(page.rows.len(), 9);
    }
    let last = source.table().row_id(9).unwrap();
    let page = fetch(&mut source, PageRequest::After { row: last, limit: usize::MAX }).unwrap();
    assert!(page.rows.is_empty());
}

#[test]
fn the_largest_row_id_is_refused_and_inserts_go_on() {
    let mut source = source(3);
    let restored = Edit::RestoreRow { row: RowId(u64::MAX), values: vec![], before: None };
    assert_eq!(source.apply(&[restored]), Err(SourceError::Limit("row IDs")));
    source.apply(&[Edit::insert(vec![]), Edit::insert(vec![])]).unwrap();
    assert_eq!(source.table().len(), 5);
    assert!(unique(&source));
}

#[test]
fn row_ids_running_out_refuse_inserts_and_never_repeat() {
    let mut source = source(1);
    let near = RowId(u64::MAX - 1);
    source.apply(&[Edit::RestoreRow { row: near, values: vec![], before: None }]).unwrap();
    let refused = source.apply(&[Edit::insert(vec![]), Edit::insert(vec![])]);
    assert_eq!(refused, Err(SourceError::Limit("row IDs")));
    assert_eq!(source.apply(&[Edit::insert(vec![])]), Err(SourceError::Limit("row IDs")));
    assert_eq!(source.table().len(), 2);
    assert!(unique(&source));
    // The rows already there can still be deleted and put back.
    let changes = source.apply(&[Edit::DeleteRow { row: near }]).unwrap();
    assert_eq!(changes.len(), 1);
    source.apply(&[Edit::RestoreRow { row: near, values: vec![], before: None }]).unwrap();
    assert_eq!(source.table().row_ids().last(), Some(&near));
}
