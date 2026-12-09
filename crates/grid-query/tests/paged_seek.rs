// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Seek paging: a source that prefers keys is asked for the block
//! next to loaded rows after or before one of them, and by position
//! for jumps; a key that no longer fits falls back to positions.

mod paged_common;

use grid_core::*;
use grid_query::*;
use paged_common::{Source, config, n, open, settle, show};

/// Every page asked for, oldest first, with its group path.
fn pages(source: &Source) -> Vec<(Vec<Value>, PageRequest)> {
    source
        .started()
        .into_iter()
        .filter_map(|(_, request)| match request {
            SourceRequest::Fetch(fetch) => Some((fetch.group_path, fetch.page)),
            _ => None,
        })
        .collect()
}

fn asked_since(source: &Source, from: usize) -> Vec<PageRequest> {
    pages(source).into_iter().skip(from).map(|(_, page)| page).collect()
}

fn id_of(source: &Source, n: usize) -> RowId {
    source.with(|memory| memory.table().row_id(n).unwrap())
}

fn assert_rows(paged: &PagedRows, rows: std::ops::Range<usize>) {
    for at in rows {
        assert_eq!(n(paged, at), Some(at as i64), "row {at}");
    }
}

#[test]
fn the_block_after_loaded_rows_is_asked_after_the_last_of_them() {
    let (source, mut paged) = open(100, config(10));
    source.prefer_seek(true);
    show(&source, &mut paged, 0..5);
    // The first block, and the margin after it, asked after row 9.
    let first = asked_since(&source, 0);
    assert_eq!(first[0], PageRequest::Range(0..10));
    assert!(first.contains(&PageRequest::After { row: id_of(&source, 9), limit: 10 }));
    assert_rows(&paged, 0..20);

    let from = pages(&source).len();
    show(&source, &mut paged, 15..25);
    // The shown block after row 19, then its margin after row 29,
    // once that has arrived.
    let after = |n| PageRequest::After { row: id_of(&source, n), limit: 10 };
    assert_eq!(asked_since(&source, from), [after(19), after(29)]);
    assert_rows(&paged, 0..40);
}

#[test]
fn a_jump_asks_by_position_and_the_block_before_by_the_first_row_after_it() {
    let (source, mut paged) = open(1_000, config(10));
    source.prefer_seek(true);
    show(&source, &mut paged, 0..5);
    let from = pages(&source).len();
    // Far from anything loaded: by position.
    show(&source, &mut paged, 500..505);
    let asked = asked_since(&source, from);
    assert_eq!(asked[0], PageRequest::Range(500..510));
    // The margin before the jump is asked before row 500.
    assert!(asked.contains(&PageRequest::Before { row: id_of(&source, 500), limit: 10 }));
    assert_rows(&paged, 490..520);
}

#[test]
fn a_source_that_does_not_prefer_keys_is_asked_by_position() {
    let (source, mut paged) = open(100, config(10));
    show(&source, &mut paged, 0..5);
    show(&source, &mut paged, 15..25);
    show(&source, &mut paged, 80..85);
    assert!(pages(&source).iter().all(|(_, page)| matches!(page, PageRequest::Range(_))));
}

/// A source that prefers keys and whose answers to fetches `bend`
/// changes, by the request they answer.
struct Bent {
    inner: Source,
    asked: Vec<(RequestId, FetchRequest)>,
    bend: Bend,
}

impl PagedSource for Bent {
    fn schema(&self) -> &[ColumnSpec] {
        self.inner.schema()
    }
    fn capabilities(&self) -> Capabilities {
        self.inner.capabilities()
    }
    fn start(&mut self, id: RequestId, request: SourceRequest) {
        if let SourceRequest::Fetch(fetch) = &request {
            self.asked.push((id, (**fetch).clone()));
        }
        self.inner.start(id, request);
    }
    fn cancel(&mut self, id: RequestId) {
        self.inner.cancel(id);
    }
    fn poll(&mut self) -> Vec<(RequestId, SourceReply)> {
        let mut replies = self.inner.poll();
        for (id, reply) in &mut replies {
            let Some((_, fetch)) = self.asked.iter().find(|(asked, _)| asked == id) else {
                continue;
            };
            if let SourceReply::Page(Ok(page)) = reply
                && let Some(error) = (self.bend)(fetch, page)
            {
                *reply = SourceReply::Page(Err(error));
            }
        }
        replies
    }
    fn changes(&mut self) -> Vec<Change> {
        self.inner.changes()
    }
}

type Bend = Box<dyn FnMut(&FetchRequest, &mut Page) -> Option<SourceError>>;

fn bent_over(table: Table, bend: Bend) -> (Source, PagedRows) {
    let source = DelayedSource::new(MemorySource::new(table), 50);
    source.prefer_seek(true);
    let wrapped = Bent { inner: source.clone(), asked: Vec::new(), bend };
    (source, PagedRows::new(Box::new(wrapped), config(10)))
}

fn bent(bend: Bend) -> (Source, PagedRows) {
    bent_over(paged_common::table(1_000), bend)
}

/// Fails every page asked by key, as for a row the source no longer
/// knows, or, with `short`, gives one row fewer before a row.
fn unfit(short: bool) -> (Source, PagedRows) {
    bent(Box::new(move |fetch, page| match (&fetch.page, short) {
        (PageRequest::Range(_), _) => None,
        (PageRequest::Before { .. }, true) => {
            page.rows.remove(0);
            None
        }
        (_, true) => None,
        (_, false) => Some(SourceError::UnknownRow(RowId(u64::MAX))),
    }))
}

#[test]
fn a_row_asked_next_to_that_is_gone_falls_back_to_positions_unreported() {
    let (source, mut paged) = unfit(false);
    paged.show(0..5, 0);
    let errors: usize = settle(&source, &mut paged).iter().map(|polled| polled.errors.len()).sum();
    assert_eq!(errors, 0);
    assert!(asked_since(&source, 0).contains(&PageRequest::Range(10..20)));
    assert_rows(&paged, 0..20);
}

#[test]
fn rows_before_a_row_that_fall_short_of_the_block_are_asked_again_by_position() {
    let (source, mut paged) = unfit(true);
    show(&source, &mut paged, 0..5);
    let from = pages(&source).len();
    show(&source, &mut paged, 500..505);
    let asked = asked_since(&source, from);
    assert!(asked.contains(&PageRequest::Before { row: id_of(&source, 500), limit: 10 }));
    assert!(asked.contains(&PageRequest::Range(490..500)));
    assert_rows(&paged, 490..520);
}

#[test]
fn an_open_groups_rows_are_asked_after_the_last_loaded_one() {
    let mut table = paged_common::table(0);
    let mut add = |team: &str, at: i64| {
        table.push(&[Value::text(team), Value::Int(at)]).unwrap();
    };
    for at in 0..60 {
        add("a", at);
    }
    let source = DelayedSource::new(MemorySource::new(table), 50);
    source.prefer_seek(true);
    let mut paged = PagedRows::new(Box::new(source.clone()), config(10));
    let query = ViewQuery {
        group_by: vec![ColumnId::new("name")],
        expanded: Expansion::All,
        ..ViewQuery::default()
    };
    paged.set_query(query).unwrap();
    show(&source, &mut paged, 0..5);
    let path = vec![Value::text("a")];
    let first = source.with(|memory| memory.table().row_id(0).unwrap());
    let ninth = source.with(|memory| memory.table().row_id(9).unwrap());
    let group = |page: &PageRequest| {
        pages(&source).iter().any(|(at, asked)| Value::same_path(at, &path) && asked == page)
    };
    assert!(group(&PageRequest::Range(0..10)));
    assert!(group(&PageRequest::After { row: ninth, limit: 10 }));
    // The group row comes first; its rows follow in order.
    assert_eq!(paged.row_id(1), Some(first));
    for at in 0..20 {
        assert_eq!(n(&paged, at + 1), Some(at as i64), "row {at}");
    }
}

#[test]
fn a_short_page_is_topped_up_after_its_own_last_row() {
    let mut first = true;
    let (source, mut paged) = bent(Box::new(move |_, page| {
        if std::mem::take(&mut first) {
            page.rows.truncate(4);
        }
        None
    }));
    show(&source, &mut paged, 0..5);
    let asked = asked_since(&source, 0);
    assert!(asked.contains(&PageRequest::After { row: id_of(&source, 3), limit: 6 }));
    assert_rows(&paged, 0..20);
}

#[test]
fn a_reload_asks_by_key_again() {
    let (source, mut paged) = unfit(false);
    show(&source, &mut paged, 0..5);
    let keyed = |source: &Source| {
        let pages = asked_since(source, 0);
        pages.iter().filter(|page| !matches!(page, PageRequest::Range(_))).count()
    };
    let before = keyed(&source);
    paged.reload();
    show(&source, &mut paged, 0..5);
    assert!(keyed(&source) > before);
    assert_rows(&paged, 0..20);
}

#[test]
fn while_an_edit_that_may_move_rows_waits_blocks_are_asked_by_position() {
    let (source, mut paged) = open(100, config(10));
    source.prefer_seek(true);
    let sort = vec![SortKey { column: ColumnId::new("n"), direction: Direction::Ascending }];
    paged.set_query(ViewQuery { sort, ..ViewQuery::default() }).unwrap();
    show(&source, &mut paged, 0..5);
    let row = paged.row_id(19).unwrap();
    paged.send(&[paged_common::set_n(row, -1)]).unwrap();
    let from = pages(&source).len();
    paged.show(25..30, source.now());
    let asked = asked_since(&source, from);
    assert!(!asked.is_empty());
    assert!(asked.iter().all(|page| matches!(page, PageRequest::Range(_))), "{asked:?}");
}

/// Groups "a" of `small` rows and "b" of `large`, open.
fn two_groups(small: i64, large: i64) -> (Table, ViewQuery) {
    let mut table = paged_common::table(0);
    for at in 0..small + large {
        let team = if at < small { "a" } else { "b" };
        table.push(&[Value::text(team), Value::Int(at)]).unwrap();
    }
    let query = ViewQuery {
        group_by: vec![ColumnId::new("name")],
        expanded: Expansion::All,
        ..ViewQuery::default()
    };
    (table, query)
}

/// Every line from 0 to `end` is loaded: a group row or a data row.
fn assert_lines(paged: &PagedRows, end: usize) {
    for line in 0..end {
        assert!(paged.group(line).is_some() || paged.row(line).is_some(), "line {line}");
    }
}

#[test]
fn a_groups_rows_in_the_margin_load_though_none_is_shown() {
    let (table, query) = two_groups(5, 60);
    let source = DelayedSource::new(MemorySource::new(table), 50);
    source.prefer_seek(true);
    let config = PagedConfig { block_rows: 10, overscan_rows: 25, ..PagedConfig::default() };
    let mut paged = PagedRows::new(Box::new(source.clone()), config);
    paged.set_query(query).unwrap();
    show(&source, &mut paged, 0..3);
    show(&source, &mut paged, 0..3);
    assert_lines(&paged, 28);
}

#[test]
fn a_groups_short_page_does_not_hold_back_the_block_after_it() {
    let (table, query) = two_groups(0, 30);
    let mut first = true;
    let (source, mut paged) = bent_over(
        table,
        Box::new(move |fetch, page| {
            if !fetch.group_path.is_empty() && std::mem::take(&mut first) {
                page.rows.truncate(5);
            }
            None
        }),
    );
    paged.set_query(query).unwrap();
    show(&source, &mut paged, 0..3);
    show(&source, &mut paged, 0..3);
    // The group row, five rows of the short page, then the block after
    // it: the five missing rows stay to be asked again when shown.
    assert_lines(&paged, 6);
    for line in 11..21 {
        assert!(paged.row(line).is_some(), "line {line}");
    }
}
