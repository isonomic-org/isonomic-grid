// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A paged grid subscribed to the rows on screen once scrolling
//! settles, and the changes the source pushes shown there.

extern crate ui as gpui;

mod common;
mod paged_support;

use common::text;
use grid_core::{ColumnId, Edit, SourceRequest, Value};
use grid_query::SubscribeConfig;
use paged_support::{LATENCY, open, pump, with};
use ui::TestAppContext;

#[ui::test]
fn the_rows_on_screen_are_subscribed_and_take_pushed_changes(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 5_000);
    with(&view, cx, |state, _| state.set_subscription(Some(SubscribeConfig::new(150, 1_000))));
    let due = with(&view, cx, |state, _| state.subscription_due()).expect("one is due");
    // The host polls when it is due; the source then takes it.
    source.advance(due.saturating_sub(source.now()));
    let now = source.now();
    assert!(with(&view, cx, |state, cx| state.poll_source(now, cx)), "more to poll");
    pump(&source, &view, cx);
    let rows = with(&view, cx, |state, _| state.subscribed_rows()).expect("subscribed");
    assert!(rows.start == 0 && rows.end < 5_000, "the window, not the whole result: {rows:?}");
    let asked =
        source.started().iter().filter(|(_, r)| matches!(r, SourceRequest::Subscribe(_))).count();
    assert_eq!(asked, 1);
    // A change pushed for a row on screen shows there.
    let id = with(&view, cx, |state, _| state.row_id(1)).unwrap();
    source.with(|memory| {
        let edit =
            Edit::SetCell { row: id, column: ColumnId::new("name"), value: Value::text("pushed") };
        grid_core::DataSource::apply(memory, &[edit]).unwrap();
    });
    source.advance(LATENCY);
    let now = source.now();
    with(&view, cx, |state, cx| state.poll_source(now, cx));
    assert_eq!(text(&view, cx, 1, 0), "pushed");
    // Hidden by the host: paused, and the source told.
    with(&view, cx, |state, _| state.pause_subscription(true));
    assert_eq!(with(&view, cx, |state, _| state.subscribed_rows()), None);
    assert_eq!(with(&view, cx, |state, _| state.subscription_due()), None);
}
