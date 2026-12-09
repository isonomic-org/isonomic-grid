// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Refused cells over a paged source, in a headless window: they keep
//! the values refused, marked failed with the source's reason, until
//! dismissed, typed again, or given a value by the source.

extern crate ui as gpui;

mod common;
mod paged_support;

use common::text;
use grid_core::{ColumnId, DataSource as _, Edit, Value};
use grid_interact::{Cell, Mark};
use paged_support::*;
use ui::{Entity, TestAppContext, VisualTestContext};

const LOCKED: &str = "the source failed: the table is locked";

fn failed(view: &Entity<grid_gpui::GridView>, cx: &mut VisualTestContext, row: usize) -> bool {
    with(view, cx, |state, _| matches!(state.cell_mark(row, 2), Some(Mark::Failed(_))))
}

/// Pastes 5 and 6 over the first two cells of N, refused.
fn refuse_a_paste(source: &Source, view: &Entity<grid_gpui::GridView>, cx: &mut VisualTestContext) {
    source.fail_edits(Some("the table is locked"));
    with(view, cx, |state, cx| {
        state.click(Cell { row: 0, column: 2 }, false, false, cx);
        state.paste_text("5\n6", cx);
    });
    pump(source, view, cx);
    source.fail_edits(None);
}

#[ui::test]
fn a_refused_batch_stays_on_screen_marked_with_the_reason(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 1_000);
    let refused = refusals(&view, cx);
    refuse_a_paste(&source, &view, cx);
    assert_eq!(*refused.borrow(), [format!("not saved: {LOCKED}")]);
    assert_eq!((text(&view, cx, 0, 2), text(&view, cx, 1, 2)), ("5".into(), "6".into()));
    assert!(failed(&view, cx, 0) && failed(&view, cx, 1));
    let why = with(&view, cx, |state, _| (state.failure(0, 2), state.active_failure()));
    assert_eq!(why, (Some(LOCKED.to_owned()), Some(LOCKED.to_owned())));
    assert_eq!(
        (stored(&source, 0, 2), stored(&source, 1, 2)),
        (Value::Int(1_000), Value::Int(999))
    );
    // The source never took the paste, so it is not a step.
    assert!(!with(&view, cx, |state, _| state.can_undo()));
    // Dismissed, a cell shows what the source holds; nothing is sent.
    let sent = batches(&source);
    assert!(with(&view, cx, |state, cx| state.dismiss_failure(0, 2, cx)));
    assert_eq!((text(&view, cx, 0, 2), failed(&view, cx, 0)), ("1000".into(), false));
    assert!(!with(&view, cx, |state, cx| state.dismiss_failure(0, 2, cx)));
    assert_eq!(with(&view, cx, |state, cx| state.dismiss_failures(cx)), 1);
    assert_eq!((text(&view, cx, 1, 2), failed(&view, cx, 1)), ("999".into(), false));
    assert_eq!(batches(&source), sent);
}

#[ui::test]
fn a_failed_cell_typed_again_is_sent_again(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 1_000);
    refuse_a_paste(&source, &view, cx);
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "7", cx)).unwrap();
    let pending = with(&view, cx, |state, _| state.cell_mark(0, 2) == Some(Mark::Pending));
    assert!(pending, "the failure gives way to the new edit");
    pump(&source, &view, cx);
    assert_eq!((text(&view, cx, 0, 2), stored(&source, 0, 2)), ("7".into(), Value::Int(7)));
    assert!(!failed(&view, cx, 0));
    // Its undo goes back to what the source held, not to the value it
    // refused.
    with(&view, cx, |state, cx| state.undo(cx));
    pump(&source, &view, cx);
    assert_eq!((text(&view, cx, 0, 2), stored(&source, 0, 2)), ("1000".into(), Value::Int(1_000)));
    // Typed again and refused again, it goes back to the same value.
    source.fail_edits(Some("no"));
    with(&view, cx, |state, cx| state.set_cell_text(1, 2, "8", cx)).unwrap();
    pump(&source, &view, cx);
    assert_eq!(text(&view, cx, 1, 2), "8");
    with(&view, cx, |state, cx| state.dismiss_failure(1, 2, cx));
    assert_eq!(text(&view, cx, 1, 2), "999");
}

#[ui::test]
fn a_value_from_elsewhere_replaces_a_failure(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 1_000);
    refuse_a_paste(&source, &view, cx);
    let row = with(&view, cx, |state, _| state.row_id(0)).unwrap();
    let edit = Edit::SetCell { row, column: ColumnId::new("n"), value: Value::Int(-1) };
    source.with(|source| source.apply(&[edit]).unwrap());
    let now = source.now() + 1;
    with(&view, cx, |state, cx| state.poll_source(now, cx));
    assert_eq!(text(&view, cx, 0, 2), "-1");
    assert!(!failed(&view, cx, 0));
    assert!(failed(&view, cx, 1), "the other cell is still failed");
}

#[ui::test]
fn a_failed_cell_keeps_its_value_when_the_rows_are_fetched_again(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 1_000);
    refuse_a_paste(&source, &view, cx);
    with(&view, cx, |state, cx| state.reload(cx));
    pump(&source, &view, cx);
    assert_eq!(text(&view, cx, 0, 2), "5");
    assert!(failed(&view, cx, 0));
    with(&view, cx, |state, cx| state.dismiss_failure(0, 2, cx));
    assert_eq!(text(&view, cx, 0, 2), "1000");
}

#[ui::test]
fn a_deleted_row_takes_its_failures_with_it(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 1_000);
    refuse_a_paste(&source, &view, cx);
    let delete = |cx: &mut VisualTestContext| {
        with(&view, cx, |state, cx| {
            state.click(Cell { row: 0, column: 0 }, false, false, cx);
            state.delete_rows(cx)
        });
        pump(&source, &view, cx);
    };
    // A delete the source refuses leaves the failure as it was.
    source.fail_edits(Some("no"));
    delete(cx);
    source.fail_edits(None);
    assert_eq!((text(&view, cx, 0, 2), failed(&view, cx, 0)), ("5".into(), true));
    delete(cx);
    assert_eq!(text(&view, cx, 0, 2), "6");
    assert!(failed(&view, cx, 0));
    assert_eq!(with(&view, cx, |state, cx| state.dismiss_failures(cx)), 1);
    assert_eq!(text(&view, cx, 0, 2), "999");
}
