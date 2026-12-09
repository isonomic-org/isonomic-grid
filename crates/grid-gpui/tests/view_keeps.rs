// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A saved view keeps the selected ranges, the pinned rows and where the
//! view is scrolled, by row and column IDs, and finds them again after
//! the rows have moved.

extern crate ui as gpui;

mod common;

use common::{open, settle};
use grid_core::*;
use grid_gpui::{GridState, GridView};
use grid_interact::{Cell, CellRange};
use ui::{Entity, TestAppContext, VisualTestContext};

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    settle(cx);
    out
}

#[ui::test]
fn ranges_pinned_rows_and_the_scroll_come_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 500);
    with(&view, cx, |state, cx| {
        state.pin_rows(1, 1, cx);
        state.click(Cell { row: 40, column: 0 }, false, false, cx);
        state.click(Cell { row: 44, column: 1 }, true, false, cx);
        state.click(Cell { row: 60, column: 2 }, false, true, cx);
        state.scroll_to(0.0, 2_000.0, cx);
    });
    settle(cx);
    let saved = with(&view, cx, |state, _| state.view_state());
    assert_eq!((saved.pinned_top, saved.pinned_bottom), (1, 1));
    assert_eq!(saved.selection.len(), 2);
    let anchor = saved.scroll_anchor.clone().expect("scrolled");
    assert_ne!(Some(anchor.row), with(&view, cx, |state, _| state.row_id(1)), "not at the top");

    // Sorted the other way, unpinned and scrolled back: the saved view
    // finds every part again by ID.
    with(&view, cx, |state, cx| {
        state.sort(2, Some(Direction::Ascending), cx);
        state.pin_rows(0, 0, cx);
        state.click(Cell { row: 0, column: 0 }, false, false, cx);
        state.scroll_to(0.0, 0.0, cx);
    });
    let skipped = with(&view, cx, |state, cx| state.set_view_state(&saved, cx));
    assert!(skipped.is_empty(), "{skipped:?}");
    settle(cx);
    let (pins, ranges) =
        with(&view, cx, |state, _| (state.pins().1, state.selection().ranges.clone()));
    assert_eq!((pins.leading, pins.trailing), (1, 1));
    let range = |a: (usize, usize), b: (usize, usize)| CellRange {
        anchor: Cell { row: a.0, column: a.1 },
        head: Cell { row: b.0, column: b.1 },
    };
    assert_eq!(ranges, [range((40, 0), (44, 1)), range((60, 2), (60, 2))]);
    let resaved = with(&view, cx, |state, _| state.view_state());
    assert_eq!(resaved.scroll_anchor, Some(anchor));
    assert_eq!(resaved.selection, saved.selection);
}

#[ui::test]
fn a_range_whose_rows_are_gone_is_said(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 50);
    with(&view, cx, |state, cx| {
        state.click(Cell { row: 3, column: 0 }, false, false, cx);
        state.click(Cell { row: 5, column: 0 }, true, false, cx);
    });
    let mut saved = with(&view, cx, |state, _| state.view_state());
    saved.selection[0].head.row = RowId(9_999);
    saved.scroll_anchor = Some(CellRef { row: RowId(9_998), column: ColumnId::new("name") });
    let skipped = with(&view, cx, |state, cx| state.set_view_state(&saved, cx));
    assert_eq!(skipped, [Skipped::Selection]);
    let ranges = with(&view, cx, |state, _| state.selection().ranges.clone());
    assert_eq!(ranges, [CellRange::single(Cell { row: 3, column: 0 })], "the active cell alone");
    // More pinned rows than there are are pinned as far as they go.
    saved.pinned_top = 40;
    saved.pinned_bottom = 40;
    drop(with(&view, cx, |state, cx| state.set_view_state(&saved, cx)));
    let pins = with(&view, cx, |state, _| state.pins().1);
    assert_eq!((pins.leading, pins.trailing), (40, 10));
}

#[ui::test]
fn a_view_saved_before_the_next_frame_keeps_the_scroll_asked_for(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 500);
    with(&view, cx, |state, cx| state.scroll_to(0.0, 2_000.0, cx));
    let saved = with(&view, cx, |state, _| state.view_state());
    with(&view, cx, |state, cx| state.scroll_to(0.0, 0.0, cx));
    // Restored and saved again at once, as a host does on `Changed`,
    // with no frame drawn in between.
    let again = view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            drop(state.set_view_state(&saved, cx));
            state.view_state()
        })
    });
    assert_eq!(again.scroll_anchor, saved.scroll_anchor);
    // An active cell that is gone goes to the end of the last range.
    let mut lost = with(&view, cx, |state, cx| {
        state.click(Cell { row: 3, column: 0 }, false, false, cx);
        state.click(Cell { row: 5, column: 1 }, true, false, cx);
        state.view_state()
    });
    lost.active = Some(CellRef { row: RowId(9_999), column: ColumnId::new("name") });
    let skipped = with(&view, cx, |state, cx| state.set_view_state(&lost, cx));
    assert_eq!(skipped, [Skipped::Active]);
    let active = with(&view, cx, |state, _| state.selection().active);
    assert_eq!(active, Cell { row: 5, column: 1 });
}
