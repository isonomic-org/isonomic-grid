// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A filter over row IDs, as a view uses to leave out hidden rows:
//! the rows and the aggregates are those of the rows left.

use std::sync::Arc;

use grid_core::*;
use grid_query::*;

fn table() -> Table {
    let mut table = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
    for n in 1..=5 {
        table.push(&[Value::Int(n)]).unwrap();
    }
    table
}

fn ids(of: &[u64]) -> Arc<[RowId]> {
    of.iter().map(|id| RowId(*id)).collect()
}

fn not(filter: Filter) -> Filter {
    Filter::Not(Box::new(filter))
}

fn shown(result: &ViewResult) -> Vec<RowId> {
    result
        .rows
        .iter()
        .filter_map(|row| match row {
            ViewRow::Data { id, .. } => Some(*id),
            _ => None,
        })
        .collect()
}

#[test]
fn a_query_with_rows_two_and_four_hidden_returns_the_others() {
    let table = table();
    let query = ViewQuery {
        filter: Some(not(Filter::Rows { ids: ids(&[2, 4, 99]) })),
        ..ViewQuery::default()
    };
    let result = execute(&table, &query).unwrap();
    assert_eq!(shown(&result), [RowId(1), RowId(3), RowId(5)]);
    let kept = ViewQuery { filter: Some(Filter::Rows { ids: ids(&[4, 2]) }), ..query };
    assert_eq!(shown(&execute(&table, &kept).unwrap()), [RowId(2), RowId(4)]);
}

#[test]
fn aggregates_with_hidden_rows_are_those_of_the_rows_left() {
    let table = table();
    let aggregates = vec![
        Aggregate { column: ColumnId::new("n"), function: AggregateFn::Sum },
        Aggregate { column: ColumnId::new("n"), function: AggregateFn::Count },
    ];
    let hidden = ViewQuery {
        filter: Some(not(Filter::Rows { ids: ids(&[2, 4]) })),
        aggregates: aggregates.clone(),
        ..ViewQuery::default()
    };
    let mut left = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
    for n in [1, 3, 5] {
        left.push(&[Value::Int(n)]).unwrap();
    }
    let reference = ViewQuery { aggregates, ..ViewQuery::default() };
    let mut source = MemorySource::new(table);
    assert_eq!(source.view(&hidden).unwrap().totals, execute(&left, &reference).unwrap().totals);
    // A hidden row deleted is passed over.
    source.apply(&[Edit::DeleteRow { row: RowId(2) }]).unwrap();
    assert_eq!(shown(&source.view(&hidden).unwrap()), [RowId(1), RowId(3), RowId(5)]);
}

#[test]
fn a_filter_over_row_ids_tests_no_column() {
    let filter = Filter::Rows { ids: ids(&[1]) };
    let mut columns = Vec::new();
    filter.columns(&mut columns);
    assert!(columns.is_empty());
    assert!(!filter.only_on(&ColumnId::new("n")));
}
