// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Changes from elsewhere at a high rate: held for the next frame and
//! applied there as one batch.

extern crate ui as gpui;

mod common;

use common::{click, open, settle, text};
use grid_core::{ColumnId, Edit, Value};
use grid_gpui::{GridState, GridView};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    view.update(cx, |view, cx| view.state().update(cx, f))
}

fn set_n(row: grid_core::RowId, n: i64) -> Edit {
    Edit::SetCell { row, column: ColumnId::new("n"), value: Value::Int(n) }
}

#[ui::test]
fn ten_thousand_updates_in_a_frame_apply_once_with_the_last_value(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 100);
    let ids: Vec<_> = (0..100).map(|row| with(&view, cx, |state, _| state.row_id(row))).collect();
    let id = ids[5].unwrap();
    let version = with(&view, cx, |state, _| state.table().version());
    // 10,000 updates to one cell, and one each to every other row.
    let others: Vec<Edit> =
        ids.iter().flatten().filter(|at| **at != id).map(|at| set_n(*at, -1)).collect();
    let (queued, before) = with(&view, cx, |state, cx| {
        for n in 0..10_000 {
            state.queue_received(&[set_n(id, n)], 1_000, cx);
        }
        state.queue_received(&others, 1_000, cx);
        (state.queued(), state.cell_text(5, 2))
    });
    assert_eq!(queued, 10_099);
    assert_eq!(before, "95", "nothing applies before the frame");
    settle(cx);
    assert_eq!(with(&view, cx, |state, _| state.queued()), 0);
    assert_eq!(text(&view, cx, 5, 2), "9999", "last value wins");
    assert_eq!(text(&view, cx, 6, 2), "-1");
    assert_eq!(
        with(&view, cx, |state, _| state.table().version()),
        version + 100,
        "one edit for each of the 100 cells set, not 10,099"
    );
    assert!(with(&view, cx, |state, _| state.cell_mark(5, 2).is_some()), "it flashes");
    assert!(!with(&view, cx, |state, _| state.can_undo()), "not a step of undo");
}

#[ui::test]
fn the_selection_stays_on_its_row_while_rows_come_and_go(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 10);
    click(&view, cx, 4, 0, Modifiers::none());
    let held = with(&view, cx, |state, _| state.row_id(4));
    let first = with(&view, cx, |state, _| state.row_id(0)).unwrap();
    let insert = Edit::InsertRow { values: vec![Value::text("new")], before: None };
    with(&view, cx, |state, cx| {
        state.queue_received(&[Edit::DeleteRow { row: first }, insert], 2_000, cx)
    });
    settle(cx);
    let active = with(&view, cx, |state, _| state.selection().active);
    assert_eq!(with(&view, cx, |state, _| state.row_id(active.row)), held);
    // Applied at once when asked, with nothing waiting after.
    let applied = with(&view, cx, |state, cx| {
        state.queue_received(&[set_n(held.unwrap(), 7)], 2_100, cx);
        state.queue_received(&[set_n(held.unwrap(), 8)], 2_100, cx);
        (state.apply_queued(cx), state.apply_queued(cx))
    });
    assert_eq!(applied, (1, 0));
}
