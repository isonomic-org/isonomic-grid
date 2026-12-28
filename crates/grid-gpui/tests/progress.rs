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

fn said(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |view, cx| view.state().read(cx).last_announcement().map(str::to_owned))
}

#[ui::test]
fn the_line_showing_and_the_work_ending_are_said_once(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 50);
    // Quick work, its line never shown, is not said.
    sort(&view, cx);
    let sorted = said(&view, cx);
    settle(cx);
    assert_eq!(said(&view, cx), sorted);
    // Work whose line shows is said to start, then to end.
    view.update(cx, |view, cx| view.set_progress_delay(Duration::ZERO, cx));
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.sort_by(2, cx)));
    draw(cx);
    draw(cx);
    assert!(shown(&view, cx));
    assert_eq!(said(&view, cx).as_deref(), Some("Loading rows…"));
    settle(cx);
    assert!(!computing(&view, cx));
    assert_eq!(said(&view, cx).as_deref(), Some("Rows loaded"));
    // Said once: drawn again, nothing new is said.
    draw(cx);
    assert_eq!(said(&view, cx).as_deref(), Some("Rows loaded"));
}
