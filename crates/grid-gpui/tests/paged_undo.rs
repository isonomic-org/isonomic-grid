// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Undo and redo of row changes over a paged source, in a headless
//! window: rows come back where they were, through the same source,
//! once it confirms; a step waits while its rows are unanswered, and
//! a refused undo leaves the step where it was.

extern crate ui as gpui;

mod common;
mod paged_support;

use common::text;
use grid_core::Value;
use grid_interact::Cell;
use paged_support::*;
use ui::{TestAppContext, VisualTestContext};

fn shown_names(
    view: &ui::Entity<grid_gpui::GridView>,
    cx: &mut VisualTestContext,
    rows: usize,
) -> Vec<String> {
    (0..rows).map(|row| text(view, cx, row, 0)).collect()
}

#[ui::test]
fn deleted_rows_come_back_where_they_were(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 300);
    let ids = with(&view, cx, |state, _| (state.row_id(2), state.row_id(4)));
    with(&view, cx, |state, cx| {
        state.click(Cell { row: 2, column: 0 }, false, false, cx);
        state.click(Cell { row: 4, column: 0 }, true, false, cx);
    });
    assert_eq!(with(&view, cx, |state, cx| state.delete_rows(cx)), 3);
    pump(&source, &view, cx);
    assert_eq!(shown_names(&view, cx, 3), names(&[0, 1, 5]));
    assert!(with(&view, cx, |state, _| state.can_undo()));
    with(&view, cx, |state, cx| state.undo(cx));
    // Back once the source confirms, under the same IDs.
    assert_eq!(stored_names(&source, 3), names(&[0, 1, 5]));
    pump(&source, &view, cx);
    assert_eq!(stored_names(&source, 6), names(&[0, 1, 2, 3, 4, 5]));
    assert_eq!(shown_names(&view, cx, 6), names(&[0, 1, 2, 3, 4, 5]));
    assert_eq!(with(&view, cx, |state, _| (state.row_id(2), state.row_id(4))), ids);
    assert_eq!(stored(&source, 3, 2), Value::Int(297));
    // Redo deletes them again; undo brings them back again.
    with(&view, cx, |state, cx| state.redo(cx));
    pump(&source, &view, cx);
    assert_eq!(stored_names(&source, 3), names(&[0, 1, 5]));
    assert_eq!(source.with(|source| source.table().len()), 297);
    with(&view, cx, |state, cx| state.undo(cx));
    pump(&source, &view, cx);
    assert_eq!(shown_names(&view, cx, 6), names(&[0, 1, 2, 3, 4, 5]));
    assert_eq!(source.with(|source| source.table().len()), 300);
}

#[ui::test]
fn an_added_row_is_taken_back_and_made_again_under_its_id(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 300);
    with(&view, cx, |state, cx| state.click(Cell { row: 1, column: 0 }, false, false, cx));
    with(&view, cx, |state, cx| state.insert_row(true, cx));
    pump(&source, &view, cx);
    let added = with(&view, cx, |state, _| state.row_id(2)).unwrap();
    assert_eq!(text(&view, cx, 2, 0), "");
    with(&view, cx, |state, cx| state.undo(cx));
    pump(&source, &view, cx);
    assert_eq!(shown_names(&view, cx, 3), names(&[0, 1, 2]));
    assert_eq!(source.with(|source| source.table().len()), 300);
    with(&view, cx, |state, cx| state.redo(cx));
    pump(&source, &view, cx);
    assert_eq!(with(&view, cx, |state, _| state.row_id(2)), Some(added));
    assert_eq!(text(&view, cx, 3, 0), "row 000002");
    assert!(!with(&view, cx, |state, _| state.can_redo()));
}

#[ui::test]
fn moved_rows_go_back_where_they_were(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 300);
    with(&view, cx, |state, cx| {
        state.click(Cell { row: 1, column: 0 }, false, false, cx);
        state.click(Cell { row: 2, column: 0 }, true, false, cx);
        state.move_rows_by(true, cx);
    });
    pump(&source, &view, cx);
    assert_eq!(stored_names(&source, 4), names(&[0, 3, 1, 2]));
    with(&view, cx, |state, cx| state.undo(cx));
    pump(&source, &view, cx);
    assert_eq!(stored_names(&source, 4), names(&[0, 1, 2, 3]));
    assert_eq!(shown_names(&view, cx, 4), names(&[0, 1, 2, 3]));
    with(&view, cx, |state, cx| state.redo(cx));
    pump(&source, &view, cx);
    assert_eq!(stored_names(&source, 4), names(&[0, 3, 1, 2]));
}

#[ui::test]
fn a_row_change_waits_for_the_source_before_it_can_be_undone(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 300);
    let refused = refusals(&view, cx);
    with(&view, cx, |state, cx| {
        state.click(Cell { row: 4, column: 0 }, false, false, cx);
        state.delete_rows(cx)
    });
    // Sent and not answered: there is a step, and it waits.
    assert!(with(&view, cx, |state, _| state.can_undo()));
    let sent = batches(&source);
    with(&view, cx, |state, cx| state.undo(cx));
    assert_eq!(
        *refused.borrow(),
        ["could not undo: the source has not answered the last change to rows yet"]
    );
    assert_eq!(batches(&source), sent, "nothing was sent");
    pump(&source, &view, cx);
    with(&view, cx, |state, cx| state.undo(cx));
    pump(&source, &view, cx);
    assert_eq!(text(&view, cx, 4, 0), "row 000004");
    assert_eq!(refused.borrow().len(), 1);
    // Its redo waits too before it can be undone again.
    with(&view, cx, |state, cx| state.redo(cx));
    with(&view, cx, |state, cx| state.undo(cx));
    assert_eq!(refused.borrow().len(), 2);
    pump(&source, &view, cx);
    assert_eq!(text(&view, cx, 4, 0), "row 000005");
}

#[ui::test]
fn a_refused_undo_leaves_the_step_to_try_again(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 300);
    let refused = refusals(&view, cx);
    with(&view, cx, |state, cx| {
        state.click(Cell { row: 4, column: 0 }, false, false, cx);
        state.delete_rows(cx)
    });
    pump(&source, &view, cx);
    source.fail_edits(Some("the table is locked"));
    with(&view, cx, |state, cx| state.undo(cx));
    pump(&source, &view, cx);
    assert_eq!(*refused.borrow(), ["could not undo: the source failed: the table is locked"]);
    assert_eq!(text(&view, cx, 4, 0), "row 000005");
    let steps = with(&view, cx, |state, _| (state.can_undo(), state.can_redo()));
    assert_eq!(steps, (true, false));
    // Once the source takes it, the step is taken back once, not twice.
    source.fail_edits(None);
    with(&view, cx, |state, cx| state.undo(cx));
    pump(&source, &view, cx);
    assert_eq!(text(&view, cx, 4, 0), "row 000004");
    let steps = with(&view, cx, |state, _| (state.can_undo(), state.can_redo()));
    assert_eq!(steps, (false, true));
    // A refused redo is back on the steps to redo.
    source.fail_edits(Some("no"));
    with(&view, cx, |state, cx| state.redo(cx));
    pump(&source, &view, cx);
    assert_eq!(refused.borrow().last().unwrap(), "could not redo: the source failed: no");
    let steps = with(&view, cx, |state, _| (state.can_undo(), state.can_redo()));
    assert_eq!(steps, (false, true));
    assert_eq!(source.with(|source| source.table().len()), 300);
}

#[ui::test]
fn undo_reaches_past_a_row_change_to_an_older_edit(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 300);
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "5", cx)).unwrap();
    pump(&source, &view, cx);
    with(&view, cx, |state, cx| {
        state.click(Cell { row: 4, column: 0 }, false, false, cx);
        state.delete_rows(cx)
    });
    pump(&source, &view, cx);
    with(&view, cx, |state, cx| state.undo(cx));
    pump(&source, &view, cx);
    with(&view, cx, |state, cx| state.undo(cx));
    pump(&source, &view, cx);
    assert_eq!((text(&view, cx, 0, 2), stored(&source, 0, 2)), ("300".into(), Value::Int(300)));
    assert_eq!(text(&view, cx, 4, 0), "row 000004");
    assert!(!with(&view, cx, |state, _| state.can_undo()));
    // Redo goes forward through both, in order.
    with(&view, cx, |state, cx| state.redo(cx));
    pump(&source, &view, cx);
    with(&view, cx, |state, cx| state.redo(cx));
    pump(&source, &view, cx);
    assert_eq!(stored(&source, 0, 2), Value::Int(5));
    assert_eq!(text(&view, cx, 4, 0), "row 000005");
}

#[ui::test]
fn a_new_edit_while_an_undo_waits_keeps_the_step_if_the_undo_is_refused(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 300);
    with(&view, cx, |state, cx| {
        state.click(Cell { row: 4, column: 0 }, false, false, cx);
        state.delete_rows(cx)
    });
    pump(&source, &view, cx);
    source.fail_edits(Some("no"));
    with(&view, cx, |state, cx| state.undo(cx));
    // Typed before the source answers: nothing to redo from here.
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "5", cx)).unwrap();
    pump(&source, &view, cx);
    source.fail_edits(None);
    // The delete is still a step, below the edit.
    let steps = with(&view, cx, |state, _| (state.can_undo(), state.can_redo()));
    assert_eq!(steps, (true, false));
    with(&view, cx, |state, cx| state.dismiss_failures(cx));
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "6", cx)).unwrap();
    pump(&source, &view, cx);
    with(&view, cx, |state, cx| state.undo(cx));
    pump(&source, &view, cx);
    assert_eq!(stored(&source, 0, 2), Value::Int(300));
    with(&view, cx, |state, cx| state.undo(cx));
    pump(&source, &view, cx);
    assert_eq!(text(&view, cx, 4, 0), "row 000004");
}

#[ui::test]
fn a_redo_refused_after_a_new_edit_does_not_come_back(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 300);
    let refused = refusals(&view, cx);
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "5", cx)).unwrap();
    pump(&source, &view, cx);
    with(&view, cx, |state, cx| state.undo(cx));
    pump(&source, &view, cx);
    // The redo is answered after the new edit, and refused.
    source.set_latency(LATENCY * 3);
    with(&view, cx, |state, cx| state.redo(cx));
    source.set_latency(LATENCY);
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "7", cx)).unwrap();
    source.advance(LATENCY);
    let now = source.now();
    with(&view, cx, |state, cx| state.poll_source(now, cx));
    assert_eq!(stored(&source, 0, 2), Value::Int(7));
    source.fail_edits(Some("no"));
    pump(&source, &view, cx);
    source.fail_edits(None);
    assert_eq!(refused.borrow().last().unwrap(), "could not redo: the source failed: no");
    assert!(!with(&view, cx, |state, _| state.can_redo()), "nothing to redo past the new edit");
    with(&view, cx, |state, cx| state.redo(cx));
    pump(&source, &view, cx);
    assert_eq!(stored(&source, 0, 2), Value::Int(7));
}

#[ui::test]
fn an_undo_or_redo_waits_for_the_source_before_it_is_stepped_back(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 300);
    let refused = refusals(&view, cx);
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "5", cx)).unwrap();
    pump(&source, &view, cx);
    with(&view, cx, |state, cx| state.undo(cx));
    let sent = batches(&source);
    with(&view, cx, |state, cx| state.redo(cx));
    assert_eq!(
        *refused.borrow(),
        ["could not redo: the source has not answered the last undo or redo yet"]
    );
    assert_eq!(batches(&source), sent);
    // Refused by the source, the step is back to undo, once.
    source.fail_edits(Some("no"));
    pump(&source, &view, cx);
    source.fail_edits(None);
    with(&view, cx, |state, cx| state.dismiss_failures(cx));
    let steps = with(&view, cx, |state, _| (state.can_undo(), state.can_redo()));
    assert_eq!(steps, (true, false));
    with(&view, cx, |state, cx| state.undo(cx));
    pump(&source, &view, cx);
    assert_eq!(stored(&source, 0, 2), Value::Int(300));
    assert!(!with(&view, cx, |state, _| state.can_undo()));
}

#[ui::test]
fn a_step_waiting_to_come_back_forgets_a_refused_value(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 300);
    // 5 is refused; 7 is taken; the undo of 7, sent before either
    // answer, is refused.
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "5", cx)).unwrap();
    source.set_latency(LATENCY * 2);
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "7", cx)).unwrap();
    source.set_latency(LATENCY * 3);
    with(&view, cx, |state, cx| state.undo(cx));
    source.set_latency(LATENCY);
    let poll = |cx: &mut VisualTestContext| {
        source.advance(LATENCY);
        let now = source.now();
        with(&view, cx, |state, cx| state.poll_source(now, cx));
    };
    source.fail_edits(Some("no"));
    poll(cx);
    source.fail_edits(None);
    poll(cx);
    source.fail_edits(Some("no"));
    poll(cx);
    source.fail_edits(None);
    assert_eq!(stored(&source, 0, 2), Value::Int(7));
    with(&view, cx, |state, cx| state.dismiss_failures(cx));
    // Undone again, 7 goes back to what the source held before it.
    with(&view, cx, |state, cx| state.undo(cx));
    pump(&source, &view, cx);
    assert_eq!(stored(&source, 0, 2), Value::Int(300));
}

#[ui::test]
fn undo_and_redo_go_one_at_a_time(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 300);
    let refused = refusals(&view, cx);
    for text in ["5", "7"] {
        with(&view, cx, |state, cx| state.set_cell_text(0, 2, text, cx)).unwrap();
        pump(&source, &view, cx);
    }
    // A second undo waits for the first; the first refused, the
    // stack still matches the cell.
    with(&view, cx, |state, cx| state.undo(cx));
    let sent = batches(&source);
    with(&view, cx, |state, cx| state.undo(cx));
    assert_eq!(batches(&source), sent);
    assert_eq!(
        refused.borrow().last().map(String::as_str),
        Some("could not undo: the source has not answered the last undo or redo yet")
    );
    source.fail_edits(Some("no"));
    pump(&source, &view, cx);
    source.fail_edits(None);
    with(&view, cx, |state, cx| state.dismiss_failures(cx));
    assert_eq!(stored(&source, 0, 2), Value::Int(7));
    // Both undone, one answer at a time; then a second redo waits too.
    for _ in 0..2 {
        with(&view, cx, |state, cx| state.undo(cx));
        pump(&source, &view, cx);
    }
    assert_eq!(stored(&source, 0, 2), Value::Int(300));
    with(&view, cx, |state, cx| state.redo(cx));
    let sent = batches(&source);
    with(&view, cx, |state, cx| state.redo(cx));
    assert_eq!(batches(&source), sent);
    source.fail_edits(Some("no"));
    pump(&source, &view, cx);
    source.fail_edits(None);
    with(&view, cx, |state, cx| state.dismiss_failures(cx));
    // Nothing newer is written over: redo goes 5 then 7.
    for want in [5, 7] {
        with(&view, cx, |state, cx| state.redo(cx));
        pump(&source, &view, cx);
        assert_eq!(stored(&source, 0, 2), Value::Int(want));
    }
}
