// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The progress line while rows are worked out in the background.

extern crate ui as gpui;

mod common;

use std::time::Duration;

use common::{open, settle};
use grid_gpui::{GridView, PROGRESS_DELAY};

use ui::{Entity, TestAppContext, VisualTestContext};

fn computing(view: &Entity<GridView>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |view, cx| view.state().read(cx).is_computing())
}

fn shown(view: &Entity<GridView>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |view, cx| view.progress_shown(cx))
}

fn draw(cx: &mut VisualTestContext) {
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// Sorts by n in the background, drawing once but not letting the work
/// run.
fn sort(view: &Entity<GridView>, cx: &mut VisualTestContext) {
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.set_background_rows(Some(1), cx);
            state.sort_by(2, cx);
        })
    });
    draw(cx);
}

#[ui::test]
fn the_line_shows_while_the_work_runs_past_the_delay(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 50);
    // Right after the work starts, the default delay has not passed.
    sort(&view, cx);
    assert!(computing(&view, cx));
    assert!(!shown(&view, cx));
    assert!(cx.debug_bounds("grid-progress").is_none());
    settle(cx);
    // With no delay, the line shows as soon as the work starts.
    view.update(cx, |view, cx| view.set_progress_delay(Duration::ZERO, cx));
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.sort_by(2, cx)));
    draw(cx);
    draw(cx);
    assert!(computing(&view, cx));
    assert!(shown(&view, cx));
    let line = cx.debug_bounds("grid-progress").expect("the progress line");
    // Over the body, under the header.
    let first = view.read_with(cx, |view, _| view.cell_bounds(0, 0)).unwrap();
    assert!(line.top() >= first.top());
    // The old rows stay usable under it, and the line goes when the
    // work ends.
    assert_eq!(
        view.update(cx, |view, cx| view.state().update(cx, |state, _| state.row_count())),
        50
    );
    settle(cx);
    assert!(!computing(&view, cx));
    assert!(!shown(&view, cx));
    assert!(cx.debug_bounds("grid-progress").is_none());
}

#[ui::test]
fn work_done_before_the_delay_shows_no_line(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 50);
    sort(&view, cx);
    settle(cx);
    cx.executor().advance_clock(PROGRESS_DELAY * 2);
    settle(cx);
    assert!(!shown(&view, cx));
    assert!(cx.debug_bounds("grid-progress").is_none());
}
