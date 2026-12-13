// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A window over rows that live elsewhere: what is fetched and when,
//! what is kept, how many rows there are said to be, and that the
//! source runs the query. The source's clock moves only when a test
//! moves it.

mod paged_common;

use grid_core::*;
use grid_query::semantics::check;
use grid_query::*;
use paged_common::*;

#[test]
fn nothing_waits_and_rows_fill_in_when_the_source_answers() {
    let (source, mut paged) = open(1_000, config(100));
    paged.show(0..30, 0);
    // Asked, and back at once with nothing.
    assert_eq!(fetched(&source), vec![0..100]);
    assert_eq!((paged.row_count(), paged.count()), (0, Count::Unknown));
    assert!(paged.is_loading() && paged.row(0).is_none());
    // Too early for an answer.
    source.advance(LATENCY - 1);
    assert!(paged.poll(source.now()).is_empty());
    source.advance(1);
    let polled = paged.poll(source.now());
    assert!(polled.loaded);
    assert_eq!((paged.row_count(), paged.count()), (1_000, Count::Exact(1_000)));
    assert_eq!(n(&paged, 0), Some(0));
    assert_eq!(n(&paged, 99), Some(99));
    // A row not loaded is a placeholder: no ID, no values.
    assert!(paged.row(100).is_none() && paged.row_id(100).is_none());
    // The margin after the rows shown is asked for next.
    assert_eq!(fetched(&source), vec![0..100, 100..200]);
    settle(&source, &mut paged);
    assert_eq!(n(&paged, 130), Some(130));
    assert!(!paged.is_loading());
    // Rows already held are not asked for again.
    show(&source, &mut paged, 10..40);
    assert_eq!(fetched(&source).len(), 2);
}

#[test]
fn a_jump_fetches_the_rows_shown_first_and_cancels_what_it_left() {
    let (source, mut paged) = open(100_000, PagedConfig { max_fetches: 8, ..config(100) });
    show(&source, &mut paged, 0..30);
    let before = fetched(&source).len();
    paged.show(50_010..50_040, source.now());
    // The block shown, then the margin after it, then before it.
    assert_eq!(fetched(&source)[before..], [50_000..50_100, 50_100..50_200, 49_900..50_000]);
    // Jumping on before any answer drops the three.
    paged.show(90_000..90_030, source.now());
    assert_eq!(source.cancelled().len(), 3);
    settle(&source, &mut paged);
    assert_eq!(n(&paged, 90_010), Some(90_010));
    // Nothing of the place passed over was kept.
    assert!(paged.row(50_010).is_none());
    // Row IDs are the source's own, whatever was loaded first.
    assert_eq!(paged.row_id(90_010), source.with(|s| s.table().row_id(90_010)));
    assert_eq!(paged.position_of(paged.row_id(90_010).unwrap()), Some(90_010));
}

#[test]
fn only_so_many_fetches_wait_at_once() {
    let config = PagedConfig { overscan_rows: 1_000, max_fetches: 2, ..config(100) };
    let (source, mut paged) = open(10_000, config);
    show(&source, &mut paged, 0..10);
    paged.show(5_000..5_010, source.now());
    assert_eq!(source.waiting(), 2);
    source.advance(LATENCY);
    paged.poll(source.now());
    assert_eq!(source.waiting(), 2);
    settle(&source, &mut paged);
    // The whole margin came in the end, two at a time.
    assert!((4_000..6_010).all(|row| paged.row(row).is_some()));
}

#[test]
fn the_cache_keeps_to_its_budget_and_what_is_shown_stays() {
    let config = PagedConfig { max_rows: 500, ..config(100) };
    let (source, mut paged) = open(20_000, config);
    for top in (0..20_000).step_by(170) {
        show(&source, &mut paged, top..(top + 40).min(20_000));
        assert!(paged.cached_rows() <= 500, "{} rows held at {top}", paged.cached_rows());
        assert!((top..(top + 40).min(20_000)).all(|row| n(&paged, row) == Some(row as i64)));
    }
    // The first rows went long ago; showing them fetches them again.
    assert!(paged.row(0).is_none());
    let before = fetched(&source).len();
    show(&source, &mut paged, 0..40);
    assert!(fetched(&source).len() > before);
    assert_eq!(n(&paged, 0), Some(0));
}

#[test]
fn a_budget_of_bytes_lets_go_of_rows_too() {
    let (source, mut paged) = open(5_000, config(100));
    show(&source, &mut paged, 0..40);
    let per_block = paged.cached_bytes() / 2;
    assert!(per_block > 0);
    let tight = PagedConfig { max_bytes: per_block * 4, ..config(100) };
    let mut paged = PagedRows::new(Box::new(source.clone()), tight);
    for top in (0..5_000).step_by(250) {
        show(&source, &mut paged, top..top + 40);
        assert!(paged.cached_bytes() <= per_block * 4 + per_block / 2);
    }
}

#[test]
fn a_window_wider_than_the_budget_is_still_held() {
    let config = PagedConfig { max_rows: 100, ..config(100) };
    let (source, mut paged) = open(5_000, config);
    show(&source, &mut paged, 1_000..1_350);
    assert!((1_000..1_350).all(|row| paged.row(row).is_some()));
}

#[test]
fn an_unknown_count_grows_as_pages_arrive_and_ends_at_a_short_page() {
    let (source, mut paged) = open(450, config(100));
    source.hide_count(true);
    assert!(!paged.capabilities().exact_count);
    paged.show(0..30, 0);
    source.advance(LATENCY);
    paged.poll(source.now());
    // One block is in: that many rows, and room to scroll on.
    assert_eq!((paged.row_count(), paged.count()), (200, Count::AtLeast(100)));
    settle(&source, &mut paged);
    assert_eq!((paged.row_count(), paged.count()), (300, Count::AtLeast(200)));
    show(&source, &mut paged, 270..300);
    assert_eq!(paged.count(), Count::AtLeast(400));
    // The block that comes back short is the end.
    show(&source, &mut paged, 380..410);
    assert_eq!((paged.row_count(), paged.count()), (450, Count::Exact(450)));
    assert_eq!(n(&paged, 449), Some(449));
    assert!(paged.row(450).is_none());
    // Nothing past the end is asked for.
    let before = fetched(&source).len();
    show(&source, &mut paged, 420..450);
    assert_eq!(fetched(&source).len(), before);
}

#[test]
fn a_count_that_ends_on_a_block_is_found_by_an_empty_page() {
    let (source, mut paged) = open(200, config(100));
    source.hide_count(true);
    show(&source, &mut paged, 0..30);
    show(&source, &mut paged, 170..200);
    show(&source, &mut paged, 200..230);
    assert_eq!((paged.row_count(), paged.count()), (200, Count::Exact(200)));
}

#[test]
fn the_source_runs_the_query_and_the_old_count_stands_until_it_answers() {
    let (source, mut paged) = open(1_000, config(100));
    show(&source, &mut paged, 0..30);
    let query = ViewQuery {
        filter: Some(Filter::Is {
            column: ColumnId::new("n"),
            compare: Compare::Lt,
            value: Value::Int(250),
        }),
        sort: vec![SortKey { column: ColumnId::new("n"), direction: Direction::Descending }],
        ..Default::default()
    };
    let version = paged.version();
    paged.set_query(query.clone()).unwrap();
    assert!(paged.version() > version);
    // The rows are placeholders, as many as before, until the answer.
    assert_eq!(paged.row_count(), 1_000);
    assert!(paged.row(0).is_none());
    show(&source, &mut paged, 0..30);
    assert_eq!(paged.count(), Count::Exact(250));
    assert_eq!((n(&paged, 0), n(&paged, 29)), (Some(249), Some(220)));
    // Every fetch since carried the query.
    let carried =
        source.started().into_iter().rev().take(2).all(
            |(_, request)| matches!(request, SourceRequest::Fetch(fetch) if fetch.query == query),
        );
    assert!(carried);
    // The same query again fetches nothing.
    let before = fetched(&source).len();
    paged.set_query(query).unwrap();
    show(&source, &mut paged, 0..30);
    assert_eq!(fetched(&source).len(), before);
    // A search runs there too, without regard to case.
    paged.set_query(ViewQuery { search: "ROW 0001".into(), ..Default::default() }).unwrap();
    show(&source, &mut paged, 0..30);
    assert_eq!(paged.count(), Count::Exact(10));
}

#[test]
fn an_answer_to_an_old_query_is_dropped() {
    let (source, mut paged) = open(1_000, config(100));
    paged.show(0..30, 0);
    let sort = vec![SortKey { column: ColumnId::new("n"), direction: Direction::Descending }];
    paged.set_query(ViewQuery { sort, ..Default::default() }).unwrap();
    paged.show(0..30, 0);
    settle(&source, &mut paged);
    assert_eq!(n(&paged, 0), Some(999));
    assert_eq!(source.cancelled().len(), 1);
}

#[test]
fn what_the_source_cannot_run_is_refused() {
    struct Plain(Vec<ColumnSpec>, bool);
    impl PagedSource for Plain {
        fn schema(&self) -> &[ColumnSpec] {
            &self.0
        }
        fn capabilities(&self) -> Capabilities {
            Capabilities { search: self.1, ..Capabilities::default() }
        }
        fn start(&mut self, _: RequestId, _: SourceRequest) {}
        fn poll(&mut self) -> Vec<(RequestId, SourceReply)> {
            Vec::new()
        }
    }
    let mut paged =
        PagedRows::new(Box::new(Plain(table(0).specs().to_vec(), false)), PagedConfig::default());
    let column = ColumnId::new("n");
    let sort = vec![SortKey { column: column.clone(), direction: Direction::Ascending }];
    let filter = Some(Filter::IsNull { column: column.clone() });
    for (query, what) in [
        (ViewQuery { sort, ..Default::default() }, "sorting"),
        (ViewQuery { search: "x".into(), ..Default::default() }, "search"),
        (ViewQuery { filter, ..Default::default() }, "filters"),
        (ViewQuery { group_by: vec![column], ..Default::default() }, "grouping"),
    ] {
        assert_eq!(paged.set_query(query), Err(SourceError::Unsupported(what)));
    }
    assert_eq!(paged.query(), &ViewQuery::default());
    assert_eq!(paged.send(&[Edit::insert(Vec::new())]), Err(SourceError::Unsupported("edits")));
    // A source that searches only plainly refuses search options.
    let mut paged =
        PagedRows::new(Box::new(Plain(table(0).specs().to_vec(), true)), PagedConfig::default());
    let plain = ViewQuery { search: "x".into(), ..Default::default() };
    assert_eq!(paged.set_query(plain.clone()), Ok(()));
    let options = SearchOptions::default().regex(true);
    let query = ViewQuery { search_options: options, ..plain };
    assert_eq!(paged.set_query(query), Err(SourceError::Unsupported("search options")));
}

#[test]
fn a_failed_fetch_leaves_placeholders_and_is_tried_again_later() {
    let (source, mut paged) = open(1_000, PagedConfig { retry_ms: 500, ..config(100) });
    source.fail_fetches(Some("offline"));
    paged.show(0..30, 0);
    let polls = settle(&source, &mut paged);
    let errors: Vec<_> = polls.iter().flat_map(|polled| &polled.errors).collect();
    assert_eq!(errors, [&SourceError::Failed("offline".into())]);
    assert!(paged.row(0).is_none());
    // Showing the rows again does not ask again at once.
    paged.show(0..30, source.now());
    assert_eq!(source.waiting(), 0);
    source.fail_fetches(None);
    source.advance(500);
    show(&source, &mut paged, 0..30);
    assert_eq!(n(&paged, 0), Some(0));
}

#[test]
fn a_retry_asks_again_at_once_and_keeps_the_rows_held() {
    let (source, mut paged) = open(1_000, PagedConfig { retry_ms: 500, ..config(100) });
    show(&source, &mut paged, 0..30);
    source.fail_fetches(Some("offline"));
    paged.show(500..530, source.now());
    settle(&source, &mut paged);
    assert!(paged.row(500).is_none());
    // A retry that fails again asks again and keeps the rows held.
    paged.retry_now();
    assert!(source.waiting() > 0, "asked again before the delay");
    let polls = settle(&source, &mut paged);
    assert!(polls.iter().any(|polled| !polled.errors.is_empty()));
    assert_eq!(n(&paged, 0), Some(0), "rows held before stay");
    source.fail_fetches(None);
    paged.retry_now();
    settle(&source, &mut paged);
    assert_eq!(n(&paged, 500), Some(500));
    assert!(!paged.is_loading());
}

#[test]
fn flat_cases_of_the_shared_semantics_hold_through_a_paged_source() {
    let failures = check(|table, query| {
        if !query.group_by.is_empty() || !query.aggregates.is_empty() {
            return execute(table, query);
        }
        let source = Immediate::new(MemorySource::new(table.clone()));
        let mut paged = PagedRows::new(Box::new(source), config(2));
        paged.set_query(query.clone())?;
        let mut rows = Vec::new();
        for _ in 0..1_000 {
            paged.show(rows.len()..rows.len() + 1, 0);
            let polled = paged.poll(0);
            if let Some(error) = polled.errors.into_iter().next() {
                return Err(error);
            }
            while let Some(id) = paged.row_id(rows.len()) {
                let row = table.row_of(id).unwrap() as u32;
                rows.push(ViewRow::Data { depth: 0, row, id });
            }
            if paged.count() == Count::Exact(rows.len()) {
                break;
            }
        }
        Ok(ViewResult::new(rows.clone(), rows.len(), Vec::new()))
    });
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn pinned_rows_are_fetched_and_kept_wherever_the_view_is() {
    let config = PagedConfig { max_rows: 400, ..config(100) };
    let (source, mut paged) = open(50_000, config);
    paged.set_pins(2, 3);
    show(&source, &mut paged, 0..30);
    for top in [20_000, 30_000, 40_000] {
        show(&source, &mut paged, top..top + 30);
        assert!([0, 1, 49_997, 49_998, 49_999].iter().all(|row| paged.row(*row).is_some()));
        assert_eq!(n(&paged, top), Some(top as i64));
    }
    // Unpinned, they go like any rows left behind.
    paged.set_pins(0, 0);
    for top in [5_000, 6_000, 7_000, 8_000, 9_000] {
        show(&source, &mut paged, top..top + 30);
    }
    assert!(paged.row(0).is_none() && paged.row(49_999).is_none());
}

#[test]
fn rows_whose_fetch_failed_still_count_as_loading() {
    let (source, mut paged) = open(1_000, PagedConfig { retry_ms: 500, ..config(100) });
    show(&source, &mut paged, 0..30);
    assert!(!paged.is_loading());
    source.fail_fetches(Some("offline"));
    show(&source, &mut paged, 500..530);
    // Nothing is in flight, and the rows are still owed: a host that
    // polls while the grid is loading comes back and the fetch is
    // tried again.
    assert!(source.waiting() == 0 && paged.is_loading());
    source.fail_fetches(None);
    source.advance(500);
    paged.poll(source.now());
    settle(&source, &mut paged);
    assert_eq!(n(&paged, 500), Some(500));
    assert!(!paged.is_loading());
}

#[test]
fn rows_pinned_at_the_bottom_wait_for_the_end_and_are_not_chased() {
    let (source, mut paged) = open(10_000, config(100));
    source.hide_count(true);
    paged.set_pins(0, 1);
    show(&source, &mut paged, 0..30);
    // The rows shown and their margin, and nothing more: the last row
    // is not known yet, so it is a placeholder and not asked for.
    assert!(fetched(&source).len() <= 3, "{:?}", fetched(&source).len());
    assert_eq!(paged.count(), Count::AtLeast(200));
    assert!(paged.row(paged.row_count() - 1).is_none());
    // Once the end is reached, the pinned row is fetched and kept.
    show(&source, &mut paged, 9_990..10_000);
    show(&source, &mut paged, 10_000..10_030);
    assert_eq!(paged.count(), Count::Exact(10_000));
    show(&source, &mut paged, 0..30);
    assert_eq!(n(&paged, 9_999), Some(9_999));
}

#[test]
fn an_empty_page_after_the_end_does_not_move_it_out() {
    let (source, mut paged) = open(450, config(100));
    source.hide_count(true);
    for top in [0, 100, 200, 300, 400] {
        show(&source, &mut paged, top..top + 30);
    }
    assert_eq!(paged.count(), Count::Exact(450));
    paged.reload();
    // The short block and the empty one after it answer in one poll.
    paged.show(420..450, source.now());
    let ranges = fetched(&source);
    assert!(ranges.ends_with(&[400..500, 500..600, 300..400]), "{ranges:?}");
    source.advance(LATENCY);
    paged.poll(source.now());
    assert_eq!((paged.row_count(), paged.count()), (450, Count::Exact(450)));
    // Nothing more is asked for: the end is where it was.
    assert_eq!(source.waiting(), 0);
    assert!(paged.row(450).is_none());
}

#[test]
fn rows_waiting_to_be_fetched_again_are_not_fresh() {
    let (source, mut paged) = open(450, config(100));
    show(&source, &mut paged, 0..30);
    assert!(paged.row(5).is_some() && paged.is_fresh(5));
    paged.reload();
    // The old rows still show until the new ones arrive, but they are
    // no longer known to be current.
    assert!(paged.row(5).is_some() && !paged.is_fresh(5));
    show(&source, &mut paged, 0..30);
    assert!(paged.is_fresh(5));
    assert!(!paged.is_fresh(10_000));
}
