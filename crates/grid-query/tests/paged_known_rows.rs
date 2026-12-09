// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rows known from a find's match past those laid out: a page asked
//! before cannot lay out fewer; one asked after says what holds.

mod paged_common;

use grid_core::*;
use paged_common::{LATENCY, config, open, settle, show};

#[test]
fn a_page_asked_before_rows_were_known_does_not_lay_out_fewer() {
    let (source, mut paged) = open(1_000, config(10));
    source.hide_count(true);
    show(&source, &mut paged, 0..5);
    // A fetch on its way, then a find says row 499 is there.
    paged.show(20..25, source.now());
    assert!(source.waiting() > 0);
    assert!(paged.know_rows(500));
    assert!(paged.row_count() >= 500);
    source.advance(LATENCY);
    paged.poll(source.now());
    assert!(paged.row_count() >= 500, "{} rows laid out", paged.row_count());
    assert_eq!(paged.count(), Count::AtLeast(500));
}

#[test]
fn a_short_page_asked_before_does_not_end_the_rows_before_those_known() {
    let (source, mut paged) = open(30, config(10));
    source.hide_count(true);
    show(&source, &mut paged, 0..5);
    // The source holds 30 rows; a page for rows 20 to 29 is on its way,
    // and would end them at 30. A find said there are 100.
    paged.show(25..28, source.now());
    assert!(paged.know_rows(100));
    source.advance(LATENCY);
    paged.poll(source.now());
    assert!(paged.row_count() >= 100, "{} rows laid out", paged.row_count());
    // Asked again, now after, the source's answer holds.
    paged.reload();
    paged.show(25..28, source.now());
    settle(&source, &mut paged);
    show(&source, &mut paged, 25..28);
    assert_eq!(paged.row_count(), 30);
}

#[test]
fn an_exact_count_asked_after_says_what_holds() {
    let (source, mut paged) = open(50, config(10));
    source.hide_count(true);
    show(&source, &mut paged, 0..5);
    assert!(paged.know_rows(200));
    source.hide_count(false);
    show(&source, &mut paged, 100..105);
    show(&source, &mut paged, 0..5);
    assert_eq!(paged.count(), Count::Exact(50));
}

#[test]
fn a_gather_asked_before_rows_were_known_does_not_end_the_rows_before_them() {
    let (source, mut paged) = open(30, config(10));
    source.hide_count(true);
    show(&source, &mut paged, 0..5);
    // One page of a gather on its way would find the end at 30; then a
    // find says there are 100.
    paged.gather(25..35).unwrap();
    assert!(paged.know_rows(100));
    settle(&source, &mut paged);
    assert!(paged.row_count() >= 100, "{} rows laid out", paged.row_count());
    // Asked after, the end it finds holds.
    paged.gather(25..35).unwrap();
    settle(&source, &mut paged);
    assert_eq!(paged.row_count(), 30);
}
