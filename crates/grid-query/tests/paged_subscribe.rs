// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A subscription to the window on screen, not the whole result:
//! asked once scrolling settles on the host's clock, asked again for
//! a new window, cancelled before a new query's, and given up for
//! fetching when the source cannot push.

mod paged_common;

use std::ops::Range;

use grid_core::*;
use grid_query::*;
use paged_common::{Source, config, open, settle};

/// Every subscription asked so far, oldest first, by ID and window.
fn asked(source: &Source) -> Vec<(RequestId, Range<usize>)> {
    (source.started().into_iter())
        .filter_map(|(id, request)| match request {
            SourceRequest::Subscribe(request) => Some((id, request.rows.clone())),
            _ => None,
        })
        .collect()
}

/// A window over 10,000 rows in blocks of 50, subscriptions settling
/// after 150 ms, with the first rows loaded.
fn subscribed() -> (Source, PagedRows) {
    let (source, mut paged) = open(10_000, config(50));
    paged.set_subscription(Some(SubscribeConfig::new(150, 1_000)));
    paged.show(0..20, source.now());
    settle(&source, &mut paged);
    (source, paged)
}

/// Moves the host's clock on and polls, as a host does at
/// [`PagedRows::subscription_due`].
fn wait(source: &Source, paged: &mut PagedRows, ms: u64) {
    source.advance(ms);
    paged.poll(source.now());
    settle(source, paged);
}

#[test]
fn the_window_on_screen_is_subscribed_once_scrolling_settles() {
    let (source, mut paged) = subscribed();
    assert!(asked(&source).is_empty(), "not before it settles");
    let due = paged.subscription_due().expect("one is due");
    assert!(due > source.now() && due <= source.now() + 150, "150 ms after the rows settled");
    wait(&source, &mut paged, 150);
    // The rows on screen and the margin, not the whole result.
    let windows: Vec<Range<usize>> = asked(&source).into_iter().map(|(_, rows)| rows).collect();
    assert_eq!(windows.len(), 1);
    assert_eq!(windows[0], 0..70);
    assert_eq!(paged.subscribed(), Some(0..70));
    assert_eq!(paged.subscription_due(), None);
}

#[test]
fn rapid_scrolling_asks_one_subscription_per_settle_and_cancels_the_old() {
    let (source, mut paged) = subscribed();
    wait(&source, &mut paged, 150);
    let first = asked(&source)[0].0;
    // Back and forth, 20 ms apart: never settled.
    for (step, start) in [500, 1_000, 200, 3_000, 2_000].into_iter().enumerate() {
        source.advance(20);
        paged.show(start..start + 20, source.now());
        assert_eq!(asked(&source).len(), 1, "no subscription while scrolling, step {step}");
    }
    wait(&source, &mut paged, 150);
    let all = asked(&source);
    assert_eq!(all.len(), 2, "one for the settle");
    assert_eq!(all[1].1, 1_950..2_070);
    assert!(source.cancelled().contains(&first), "the old window's is cancelled");
    assert_eq!(paged.subscribed(), Some(1_950..2_070));
}

#[test]
fn a_new_query_cancels_the_old_subscription_before_the_new_one() {
    let (source, mut paged) = subscribed();
    wait(&source, &mut paged, 150);
    let first = asked(&source)[0].0;
    let sorted =
        ViewQuery { sort: vec![SortKey::new("n", Direction::Descending)], ..ViewQuery::default() };
    paged.set_query(sorted.clone()).unwrap();
    assert!(source.cancelled().contains(&first), "cancelled with the query");
    assert_eq!(paged.subscribed(), None);
    paged.show(0..20, source.now());
    settle(&source, &mut paged);
    wait(&source, &mut paged, 150);
    let started = source.started();
    let last = started.iter().rev().find_map(|(_, request)| match request {
        SourceRequest::Subscribe(request) => Some(request.query.clone()),
        _ => None,
    });
    assert_eq!(last, Some(sorted), "the new one is for the new query");
}

#[test]
fn a_window_left_while_its_subscription_is_asked_is_cancelled_when_it_answers() {
    let (source, mut paged) = subscribed();
    source.advance(150);
    paged.poll(source.now());
    let (id, _) = asked(&source)[0].clone();
    // The rows move before the source answers.
    paged.show(4_000..4_020, source.now());
    settle(&source, &mut paged);
    assert!(source.cancelled().contains(&id), "taken for a window left: cancelled");
    assert_eq!(paged.subscribed(), None);
    wait(&source, &mut paged, 150);
    assert_eq!(paged.subscribed(), Some(3_950..4_070));
}

#[test]
fn a_failed_subscription_falls_back_to_fetching_and_is_asked_again() {
    let (source, mut paged) = subscribed();
    source.fail_subscriptions(Some("no push here"));
    wait(&source, &mut paged, 150);
    assert_eq!(paged.subscribed(), None);
    assert_eq!(asked(&source).len(), 1);
    // The rows are still fetched as they come into view.
    paged.show(500..520, source.now());
    settle(&source, &mut paged);
    assert!(paged.row(510).is_some());
    source.fail_subscriptions(None);
    wait(&source, &mut paged, 1_000);
    assert_eq!(paged.subscribed(), Some(450..570), "asked again after the retry time");
}

#[test]
fn no_subscription_for_no_rows_a_pause_or_a_source_that_answers_at_once() {
    let (source, mut paged) = subscribed();
    paged.pause_subscription(true);
    wait(&source, &mut paged, 1_000);
    assert!(asked(&source).is_empty(), "paused by the host");
    paged.pause_subscription(false);
    wait(&source, &mut paged, 150);
    assert_eq!(paged.subscribed(), Some(0..70));
    // No rows: nothing to subscribe to, and the old one goes.
    let nothing = ViewQuery { search: "no such row".into(), ..ViewQuery::default() };
    paged.set_query(nothing).unwrap();
    paged.show(0..20, source.now());
    settle(&source, &mut paged);
    wait(&source, &mut paged, 1_000);
    assert_eq!(paged.row_count(), 0);
    assert_eq!(asked(&source).len(), 1);
    // A source that answers at once has nothing to push: it refuses.
    let table = paged_common::table(100);
    let mut now = PagedRows::new(Box::new(Immediate::new(MemorySource::new(table))), config(50));
    now.set_subscription(Some(SubscribeConfig::new(0, 1_000)));
    now.show(0..20, 0);
    now.poll(0);
    now.poll(0);
    assert_eq!(now.subscribed(), None);
}
