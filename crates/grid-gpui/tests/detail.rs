// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Master and detail: a band under a row, filled by the host, opened and
//! closed by the row's ID.

extern crate ui as gpui;

mod common;

use common::{keys, open, settle};
use grid_core::*;
use grid_gpui::{GridState, GridView};
use ui::{
    Entity, InteractiveElement as _, IntoElement as _, ParentElement as _, Styled as _,
    TestAppContext, VisualTestContext,
};

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    // A band that moved is drawn in the frame after the one that laid
    // its row out, as a window draws again at once.
    settle(cx);
    settle(cx);
    out
}

fn top(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize) -> f32 {
    f32::from(view.read_with(cx, |view, _| view.cell_bounds(row, 0)).unwrap().origin.y)
}

fn height(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize) -> f32 {
    f32::from(view.read_with(cx, |view, _| view.cell_bounds(row, 0)).unwrap().size.height)
}

fn with_details(cx: &mut TestAppContext) -> (Entity<GridView>, &mut VisualTestContext) {
    let (view, cx) = open(cx, 30);
    view.update(cx, |view, _| {
        view.set_detail(|id, _, _| {
            ui::div()
                .debug_selector(move || format!("detail-{}", id.0))
                .size_full()
                .child(format!("Detail of {}", id.0))
                .into_any_element()
        })
    });
    with(&view, cx, |state, cx| state.set_detail_rems(Some(4.0), cx));
    (view, cx)
}

#[ui::test]
fn an_open_detail_band_sits_under_its_row_and_follows_it(cx: &mut TestAppContext) {
    let (view, cx) = with_details(cx);
    let (row_height, second) = (height(&view, cx, 7), top(&view, cx, 8));
    let id = with(&view, cx, |state, _| state.row_id(7)).unwrap();
    with(&view, cx, |state, cx| state.set_detail_open(id, true, cx));
    // The row keeps its height; the rows after it move down by the band.
    assert_eq!(height(&view, cx, 7), row_height);
    let rem = 16.0;
    let moved = top(&view, cx, 8) - second;
    assert!((moved - 4.0 * rem).abs() < 1.0, "moved {moved}");
    let band =
        cx.debug_bounds(Box::leak(format!("detail-{}", id.0).into_boxed_str())).expect("drawn");
    let below = top(&view, cx, 7) + row_height;
    assert!((f32::from(band.origin.y) - below).abs() < 1.0, "{band:?} {below}");
    // Sorted the other way, the band stays with its row, wherever it is.
    with(&view, cx, |state, cx| state.sort(0, Some(Direction::Descending), cx));
    assert!(with(&view, cx, |state, _| state.is_detail_open(id)));
    let at =
        with(&view, cx, |state, _| (0..30).find(|row| state.row_id(*row) == Some(id))).unwrap();
    let band = cx.debug_bounds(Box::leak(format!("detail-{}", id.0).into_boxed_str())).unwrap();
    let below = top(&view, cx, at) + row_height;
    assert!((f32::from(band.origin.y) - below).abs() < 1.0);
    // No bands: rows as before.
    with(&view, cx, |state, cx| state.set_detail_rems(None, cx));
    assert!((top(&view, cx, at + 1) - top(&view, cx, at) - row_height).abs() < 0.5);
}

#[ui::test]
fn alt_right_and_alt_left_open_and_close_a_rows_detail(cx: &mut TestAppContext) {
    let (view, cx) = with_details(cx);
    let id = with(&view, cx, |state, _| state.row_id(0)).unwrap();
    keys(cx, "alt-right");
    assert!(with(&view, cx, |state, _| state.is_detail_open(id)));
    keys(cx, "alt-left");
    assert!(!with(&view, cx, |state, _| state.is_detail_open(id)));
    assert!(with(&view, cx, |state, cx| state.toggle_detail(0, cx)));
    assert!(with(&view, cx, |state, _| state.is_detail_open(id)));
}

#[ui::test]
fn a_detail_height_that_is_no_height_is_none_and_a_huge_one_is_cut(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 5);
    for bad in [f32::NAN, -1.0, 0.0, f32::INFINITY] {
        with(&view, cx, |state, cx| state.set_detail_rems(Some(bad), cx));
        assert_eq!(with(&view, cx, |state, _| state.detail_rems()), None, "{bad}");
    }
    with(&view, cx, |state, cx| state.set_detail_rems(Some(1e9), cx));
    assert_eq!(with(&view, cx, |state, _| state.detail_rems()), Some(100.0));
    // Without bands a row has none to open.
    with(&view, cx, |state, cx| state.set_detail_rems(None, cx));
    assert!(!with(&view, cx, |state, cx| state.toggle_detail(0, cx)));
}

#[ui::test]
fn a_small_table_with_bands_open_keeps_its_cells_height(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 5);
    view.update(cx, |view, _| view.set_detail(|_, _, _| ui::div().into_any_element()));
    let row_height = height(&view, cx, 0);
    with(&view, cx, |state, cx| state.set_detail_rems(Some(3.0), cx));
    for row in [0, 2] {
        let id = with(&view, cx, |state, _| state.row_id(row)).unwrap();
        with(&view, cx, |state, cx| state.set_detail_open(id, true, cx));
    }
    for row in 0..5 {
        assert_eq!(height(&view, cx, row), row_height, "row {row}");
    }
    // A deleted row's band goes with it.
    let id = with(&view, cx, |state, _| state.row_id(2)).unwrap();
    with(&view, cx, |state, cx| {
        state.click(grid_interact::Cell { row: 2, column: 0 }, false, false, cx);
        state.delete_rows(cx);
    });
    assert!(!with(&view, cx, |state, _| state.is_detail_open(id)));
}

#[ui::test]
fn a_pinned_rows_band_is_not_drawn_over_the_pins(cx: &mut TestAppContext) {
    let (view, cx) = with_details(cx);
    let id = with(&view, cx, |state, _| state.row_id(0)).unwrap();
    with(&view, cx, |state, cx| {
        state.set_detail_open(id, true, cx);
        state.pin_rows(1, 0, cx);
    });
    let name: &'static str = Box::leak(format!("detail-{}", id.0).into_boxed_str());
    assert!(cx.debug_bounds(name).is_none());
    // Nor is the pinned row taller by it.
    assert!((top(&view, cx, 2) - top(&view, cx, 1) - height(&view, cx, 1)).abs() < 0.5);
    let pinned = with(&view, cx, |state, _| state.row_id(0)).unwrap();
    assert_eq!(pinned, id);
}

#[ui::test]
fn a_band_moves_with_its_row_in_the_frame_that_scrolls(cx: &mut TestAppContext) {
    let (view, cx) = with_details(cx);
    let id = with(&view, cx, |state, _| state.row_id(7)).unwrap();
    with(&view, cx, |state, cx| state.set_detail_open(id, true, cx));
    let name: &'static str = Box::leak(format!("detail-{}", id.0).into_boxed_str());
    let before = f32::from(cx.debug_bounds(name).unwrap().origin.y);
    // One frame only.
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.scroll_to(0.0, 40.0, cx)));
    settle(cx);
    let after = f32::from(cx.debug_bounds(name).unwrap().origin.y);
    assert!((before - after - 40.0).abs() < 1.0, "{before} {after}");
    let row_height = height(&view, cx, 7);
    assert!((after - (top(&view, cx, 7) + row_height)).abs() < 1.0);
}

#[ui::test]
fn a_row_with_a_tall_band_is_revealed_by_its_cells(cx: &mut TestAppContext) {
    let (view, cx) = with_details(cx);
    with(&view, cx, |state, cx| state.set_detail_rems(Some(100.0), cx));
    let id = with(&view, cx, |state, _| state.row_id(3)).unwrap();
    with(&view, cx, |state, cx| state.set_detail_open(id, true, cx));
    // Down from row 2 onto row 3: its cells show, whatever the band.
    with(&view, cx, |state, cx| {
        state.click(grid_interact::Cell { row: 2, column: 0 }, false, false, cx)
    });
    keys(cx, "down");
    settle(cx);
    let cell = view.read_with(cx, |view, _| view.cell_bounds(3, 0)).unwrap();
    let grid = view.read_with(cx, |view, _| view.bounds());
    assert!(cell.top() >= grid.top() && cell.bottom() <= grid.bottom(), "{cell:?} in {grid:?}");
}
