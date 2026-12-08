// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A table behind a delay, and a window over it.
#![allow(dead_code)]

use grid_core::*;
use grid_query::*;

pub type Source = DelayedSource<MemorySource>;

/// How long the source takes to answer, in its own milliseconds.
pub const LATENCY: u64 = 50;

pub fn table(rows: usize) -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    for index in 0..rows {
        table.push(&[Value::text(&format!("row {index:05}")), Value::Int(index as i64)]).unwrap();
    }
    table
}

pub fn config(block_rows: usize) -> PagedConfig {
    PagedConfig { block_rows, overscan_rows: block_rows, ..PagedConfig::default() }
}

pub fn open(rows: usize, config: PagedConfig) -> (Source, PagedRows) {
    let source = DelayedSource::new(MemorySource::new(table(rows)), LATENCY);
    let paged = PagedRows::new(Box::new(source.clone()), config);
    (source, paged)
}

/// Lets the source answer until nothing is waiting, and gives back
/// everything the polls took in.
pub fn settle(source: &Source, paged: &mut PagedRows) -> Vec<Polled> {
    let mut polls = Vec::new();
    for _ in 0..1_000 {
        if source.waiting() == 0 {
            break;
        }
        source.advance(LATENCY);
        polls.push(paged.poll(source.now()));
    }
    assert_eq!(source.waiting(), 0, "the source never ran dry");
    polls
}

/// Shows rows and waits for them.
pub fn show(source: &Source, paged: &mut PagedRows, rows: std::ops::Range<usize>) {
    paged.show(rows, source.now());
    settle(source, paged);
}

/// The ranges fetched so far, oldest first.
pub fn fetched(source: &Source) -> Vec<std::ops::Range<usize>> {
    source
        .started()
        .into_iter()
        .filter_map(|(_, request)| match request {
            SourceRequest::Fetch(fetch) => match fetch.page {
                PageRequest::Range(range) => Some(range),
                _ => None,
            },
            SourceRequest::Apply(_) => None,
        })
        .collect()
}

pub fn n(paged: &PagedRows, position: usize) -> Option<i64> {
    match paged.value(position, 1)? {
        Value::Int(n) => Some(*n),
        _ => None,
    }
}

pub fn set_n(row: RowId, n: i64) -> Edit {
    Edit::SetCell { row, column: ColumnId::new("n"), value: Value::Int(n) }
}
