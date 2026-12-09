// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A pivot asked of a paged source: the same as the local pivot.

mod paged_common;

use grid_core::*;
use grid_query::*;
use paged_common::{Source, config, settle};

fn col(id: &str) -> ColumnId {
    ColumnId::new(id)
}

/// Names and numbers, with a team and a year.
fn sales() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("team", "Team", ColumnType::Text),
        ColumnSpec::new("year", "Year", ColumnType::Int),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    for at in 0..300i64 {
        let team = ["core", "apps", "infra"][at as usize % 3];
        table.push(&[Value::text(team), Value::Int(2024 + at % 4), Value::Int(at)]).unwrap();
    }
    table
}

fn pivoted() -> ViewQuery {
    let spec = PivotSpec {
        rows: vec![PivotField::new("team")],
        columns: vec![PivotField::new("year")],
        values: vec![Aggregate { column: col("n"), function: AggregateFn::Sum }],
        totals: PivotTotals::default(),
        row_order: None,
    };
    let filter = Filter::Is { column: col("n"), compare: Compare::Lt, value: Value::Int(250) };
    ViewQuery { pivot: Some(spec), filter: Some(filter), ..ViewQuery::default() }
}

fn open() -> (Source, PagedRows) {
    let source = DelayedSource::new(MemorySource::new(sales()), 50);
    let paged = PagedRows::new(Box::new(source.clone()), config(10));
    (source, paged)
}

#[test]
fn the_source_answers_the_pivot_the_table_gives() {
    let (source, mut paged) = open();
    let id = paged.ask_pivot(pivoted()).unwrap();
    assert!(paged.is_asking());
    let polls = settle(&source, &mut paged);
    let answer = polls.into_iter().flat_map(|polled| polled.answers).find(|(at, _)| *at == id);
    let Some((_, Answer::Pivot(Ok(result)))) = answer else { panic!("no pivot came") };
    assert_eq!(*result, pivot(&sales(), &pivoted()).unwrap());
    assert!(!paged.is_asking());
}

#[test]
fn a_pivot_is_refused_without_the_capability_or_as_rows() {
    struct NoPivot(Source);
    impl PagedSource for NoPivot {
        fn schema(&self) -> &[ColumnSpec] {
            self.0.schema()
        }
        fn capabilities(&self) -> Capabilities {
            Capabilities { pivot: false, ..self.0.capabilities() }
        }
        fn start(&mut self, id: RequestId, request: SourceRequest) {
            self.0.start(id, request);
        }
        fn poll(&mut self) -> Vec<(RequestId, SourceReply)> {
            self.0.poll()
        }
    }
    let source = DelayedSource::new(MemorySource::new(sales()), 50);
    let mut paged = PagedRows::new(Box::new(NoPivot(source)), config(10));
    assert_eq!(paged.ask_pivot(pivoted()), Err(SourceError::Unsupported("pivot")));
    let (_, mut paged) = open();
    assert_eq!(paged.set_query(pivoted()), Err(SourceError::Unsupported("a pivot as rows")));
    assert_eq!(
        paged.ask_pivot(ViewQuery::default()),
        Err(SourceError::Refused("the query has no pivot"))
    );
}

#[test]
fn the_pivots_own_refusal_comes_back_as_its_answer() {
    let (source, mut paged) = open();
    let mut bad = pivoted();
    if let Some(spec) = &mut bad.pivot {
        spec.values.clear();
    }
    let id = paged.ask_pivot(bad).unwrap();
    let polls = settle(&source, &mut paged);
    let answer = polls.into_iter().flat_map(|polled| polled.answers).find(|(at, _)| *at == id);
    assert!(matches!(answer, Some((_, Answer::Pivot(Err(SourceError::Refused(_)))))));
}
