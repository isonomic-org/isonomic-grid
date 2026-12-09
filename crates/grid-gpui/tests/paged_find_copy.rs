// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Find and copy over a paged source when the columns change while
//! the source answers, a find match past the rows known, and why a
//! find found nothing to say, in headless windows.

extern crate ui as gpui;

mod common;
mod paged_support;

use std::cell::RefCell;
use std::rc::Rc;

use common::{active, keys, settle};
use grid_core::*;
use grid_gpui::GridView;
use grid_interact::Cell;
use paged_support::{LATENCY, open, pump, refusals, with};
use ui::{Entity, TestAppContext, VisualTestContext};

fn label(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |view, _| view.find_label())
}

#[ui::test]
fn a_find_answered_after_its_column_moved_lands_on_that_column(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 1_000);
    keys(cx, "secondary-shift-f");
    cx.simulate_input("row 000500");
    settle(cx);
    pump(&source, &view, cx);
    keys(cx, "enter");
    // The name column moves to the end before the source answers.
    with(&view, cx, |state, cx| state.move_column(0, 2, cx));
    pump(&source, &view, cx);
    assert_eq!(active(&view, cx), Cell { row: 500, column: 2 });
}

#[ui::test]
fn a_copy_answered_after_its_column_was_hidden_holds_that_column(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 1_000);
    // The names of rows 0 to 299: rows past 199 are not loaded.
    with(&view, cx, |state, cx| state.click(Cell { row: 0, column: 0 }, false, false, cx));
    with(&view, cx, |state, cx| state.click(Cell { row: 299, column: 0 }, true, false, cx));
    let copied = Rc::new(RefCell::new(None));
    let into = copied.clone();
    with(&view, cx, |state, cx| {
        state.copy_cells_with(cx, move |copy, _| *into.borrow_mut() = Some(copy));
    });
    assert!(copied.borrow().is_none(), "the copy waits for rows");
    with(&view, cx, |state, cx| state.hide_column(0, cx));
    pump(&source, &view, cx);
    let copy = copied.borrow_mut().take().expect("the copy came").unwrap();
    let lines: Vec<&str> = copy.export.text.lines().collect();
    assert_eq!(lines.len(), 300);
    assert_eq!((lines[0], lines[299]), ("row 000000", "row 000299"));
}

#[ui::test]
fn a_find_match_past_the_rows_known_is_gone_to(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 2_000);
    source.hide_count(true);
    with(&view, cx, |state, cx| state.reload(cx));
    pump(&source, &view, cx);
    let refused = refusals(&view, cx);
    let known = with(&view, cx, |state, _| state.row_count());
    assert!(known < 1_500, "{known} rows known");
    keys(cx, "secondary-shift-f");
    cx.simulate_input("row 001500");
    settle(cx);
    pump(&source, &view, cx);
    keys(cx, "enter");
    pump(&source, &view, cx);
    assert!(refused.borrow().is_empty(), "{:?}", refused.borrow());
    assert_eq!(active(&view, cx), Cell { row: 1_500, column: 0 });
    common::next_frames(cx);
    assert!(view.read_with(cx, |view, _| view.visible_rows()).contains(&1_500));
    pump(&source, &view, cx);
    assert_eq!(common::text(&view, cx, 1_500, 0), "row 001500");
}

#[ui::test]
fn a_find_the_source_cannot_answer_says_why_in_the_bar(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 1_000);
    let refused = refusals(&view, cx);
    source.fail_fetches(Some("offline"));
    keys(cx, "secondary-shift-f");
    cx.simulate_input("row 000500");
    settle(cx);
    pump(&source, &view, cx);
    let shown = label(&view, cx).unwrap_or_default();
    assert!(shown.starts_with("Could not find:") && shown.contains("offline"), "{shown}");
    keys(cx, "enter");
    pump(&source, &view, cx);
    assert!(refused.borrow().iter().any(|why| why.contains("offline")), "{:?}", refused.borrow());
    source.fail_fetches(None);
    let _ = LATENCY;
}

#[ui::test]
fn an_edit_and_its_undo_both_refused_leave_no_step(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 300);
    // The edit is answered first, then its undo, sent before that.
    source.fail_edits(Some("no"));
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "5", cx)).unwrap();
    source.set_latency(LATENCY * 2);
    with(&view, cx, |state, cx| state.undo(cx));
    source.set_latency(LATENCY);
    pump(&source, &view, cx);
    source.fail_edits(None);
    assert_eq!(paged_support::stored(&source, 0, 2), Value::Int(300));
    assert!(!with(&view, cx, |state, _| state.can_undo()));
    assert!(!with(&view, cx, |state, _| state.can_redo()));
}

#[ui::test]
fn an_undo_of_a_refused_edit_leaves_nothing_to_redo(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 300);
    source.set_latency(LATENCY * 2);
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "5", cx)).unwrap();
    source.set_latency(LATENCY * 3);
    with(&view, cx, |state, cx| state.undo(cx));
    source.set_latency(LATENCY);
    // The edit is refused; its undo, which asks for what the source
    // holds, is taken.
    source.fail_edits(Some("no"));
    source.advance(LATENCY * 2);
    let now = source.now();
    with(&view, cx, |state, cx| state.poll_source(now, cx));
    source.fail_edits(None);
    pump(&source, &view, cx);
    assert_eq!(paged_support::stored(&source, 0, 2), Value::Int(300));
    assert!(!with(&view, cx, |state, _| state.can_undo()));
    assert!(!with(&view, cx, |state, _| state.can_redo()));
}
