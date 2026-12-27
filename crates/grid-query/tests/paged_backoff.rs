// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fetches that keep failing are tried again less and less often, up
//! to a cap; rows arriving, or a new query, start the wait over.

mod paged_common;

use grid_query::*;
use paged_common::{config, n, open, settle, show};

#[test]
fn the_wait_doubles_up_to_a_cap() {
    let config = PagedConfig { retry_ms: 2_000, ..PagedConfig::default() };
    let waits: Vec<u64> = (0..8).map(|streak| config.retry_delay(streak)).collect();
    assert_eq!(waits, [2_000, 4_000, 8_000, 16_000, 32_000, 60_000, 60_000, 60_000]);
    assert_eq!(PagedConfig { retry_ms: 0, ..config }.retry_delay(9), 0);
    let long = PagedConfig { retry_ms: 90_000, ..config };
    assert_eq!(long.retry_delay(3), 90_000, "a longer delay than the cap is kept");
    assert_eq!(PagedConfig { retry_ms: u64::MAX, ..config }.retry_delay(u32::MAX), u64::MAX);
}

/// Whether the rows are asked for again `wait` after the last failure,
/// and not a moment before.
fn asked_again_after(source: &paged_common::Source, paged: &mut PagedRows, wait: u64) -> bool {
    source.advance(wait - 1);
    paged.poll(source.now());
    let early = source.waiting() > 0;
    source.advance(1);
    paged.poll(source.now());
    !early && source.waiting() > 0
}

#[test]
fn failures_in_a_row_wait_longer_and_rows_arriving_start_over() {
    let (source, mut paged) = open(1_000, PagedConfig { retry_ms: 500, ..config(100) });
    source.fail_fetches(Some("offline"));
    show(&source, &mut paged, 0..30);
    for wait in [500, 1_000, 2_000, 4_000] {
        assert!(asked_again_after(&source, &mut paged, wait), "after {wait} ms");
        settle(&source, &mut paged);
    }
    source.fail_fetches(None);
    paged.retry_now();
    settle(&source, &mut paged);
    assert_eq!(n(&paged, 0), Some(0));
    // A failure after rows came waits the first delay again.
    source.fail_fetches(Some("offline"));
    show(&source, &mut paged, 600..630);
    assert!(asked_again_after(&source, &mut paged, 500));
}
