// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Merged cells, in headless windows: an area of cells laid out,
//! painted, hit and moved over as its top-left cell.

extern crate ui as gpui;

mod common;

use common::{active, keys, open, settle};
use grid_core::*;
use grid_gpui::{AccessibleRole, CellSpan, GridState, GridView, MergeRefusal};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext, point, px};

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    settle(cx);
    out
}

/// A grid whose rows 2 and 3 have their name and team merged.
fn merged(cx: &mut TestAppContext) -> (Entity<GridView>, &mut VisualTestContext) {
    let (view, cx) = open(cx, 20);
    let refused = with(&view, cx, |state, cx| {
        let id = state.row_id(2).unwrap();
        state.set_cell_spans(vec![CellSpan::new(id, ColumnId::new("name"), 2, 2)], cx)
    });
    assert!(refused.is_empty(), "{refused:?}");
    (view, cx)
}

#[ui::test]
fn the_area_is_laid_out_as_one_cell_and_hit_as_its_top_left(cx: &mut TestAppContext) {
    let (view, cx) = merged(cx);
    let right = view.read_with(cx, |view, _| view.cell_bounds(1, 1)).unwrap();
    // A press on the covered bottom-right cell selects the top-left.
    let inside = point(right.origin.x + px(4.), right.origin.y + right.size.height * 2.5);
    cx.simulate_click(inside, Modifiers::none());
    settle(cx);
    let at = active(&view, cx);
    assert_eq!((at.row, at.column), (2, 0));
}

#[ui::test]
fn arrow_right_moves_into_the_area_then_past_it(cx: &mut TestAppContext) {
    let (view, cx) = merged(cx);
    common::click(&view, cx, 4, 0, Modifiers::none());
    keys(cx, "up");
    let at = active(&view, cx);
    assert_eq!((at.row, at.column), (2, 0), "up from below lands on the top-left");
    keys(cx, "right");
    let at = active(&view, cx);
    assert_eq!((at.row, at.column), (2, 2), "right leaves past the area");
    keys(cx, "left");
    let at = active(&view, cx);
    assert_eq!((at.row, at.column), (2, 0), "left comes back into it");
    keys(cx, "down");
    let at = active(&view, cx);
    assert_eq!((at.row, at.column), (4, 0), "down leaves past its bottom");
}

#[ui::test]
fn covered_cells_are_left_out_of_assistive_technology_and_the_top_left_says_its_spans(
    cx: &mut TestAppContext,
) {
    let (view, cx) = merged(cx);
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    settle(cx);
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let cells: Vec<_> = nodes
        .iter()
        .filter(|node| node.role == AccessibleRole::Cell && matches!(node.row, Some(2 | 3)))
        .map(|node| (node.row.unwrap(), node.column, node.span))
        .collect();
    assert_eq!(cells, [(2, 0, Some((2, 2))), (2, 2, None), (3, 2, None)]);
}

#[ui::test]
fn a_sort_that_breaks_the_rows_apart_drops_the_area_for_that_view(cx: &mut TestAppContext) {
    let (view, cx) = merged(cx);
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    with(&view, cx, |state, cx| state.sort(2, Some(Direction::Ascending), cx));
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    assert!(nodes.iter().all(|node| node.span.is_none()));
    // Sorted back, the area is there again.
    with(&view, cx, |state, cx| state.sort(2, None, cx));
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    assert!(nodes.iter().any(|node| node.span == Some((2, 2))));
}

#[ui::test]
fn overlapping_and_oversized_areas_are_refused(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 20);
    let refused = with(&view, cx, |state, cx| {
        let (a, b) = (state.row_id(0).unwrap(), state.row_id(1).unwrap());
        let name = ColumnId::new("name");
        state.set_cell_spans(
            vec![
                CellSpan::new(a, name.clone(), 2, 2),
                CellSpan::new(b, ColumnId::new("team"), 2, 2),
                CellSpan::new(b, name.clone(), 1_000_000, 1),
                CellSpan::new(b, name.clone(), 1, 1),
                CellSpan::new(a, ColumnId::new("nowhere"), 2, 1),
            ],
            cx,
        )
    });
    assert_eq!(
        refused,
        [
            (1, MergeRefusal::Overlaps),
            (2, MergeRefusal::TooLarge),
            (3, MergeRefusal::TooSmall),
            (4, MergeRefusal::Outside),
        ]
    );
    assert_eq!(with(&view, cx, |state, _| state.cell_spans().len()), 1);
}

#[ui::test]
fn an_area_crossing_into_pinned_columns_is_left_out(cx: &mut TestAppContext) {
    let (view, cx) = merged(cx);
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    with(&view, cx, |state, cx| state.pin_columns(1, 0, cx));
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    assert!(nodes.iter().all(|node| node.span.is_none()));
}

#[ui::test]
fn the_area_paints_once_and_its_outline_covers_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 20);
    let before = view.read_with(cx, |view, _| view.painted_cells());
    let (one, right) =
        view.read_with(cx, |view, _| (view.cell_bounds(2, 0), view.cell_bounds(2, 1)));
    let (one, right) = (one.unwrap(), right.unwrap());
    with(&view, cx, |state, cx| {
        let id = state.row_id(2).unwrap();
        state.set_cell_spans(vec![CellSpan::new(id, ColumnId::new("name"), 2, 2)], cx)
    });
    let after = view.read_with(cx, |view, _| view.painted_cells());
    assert_eq!(before - after, 3, "the three covered cells are not painted");
    common::click(&view, cx, 2, 0, Modifiers::none());
    let outline = view.read_with(cx, |view, _| view.focus_outline()).unwrap();
    let width = f32::from(right.origin.x + right.size.width - one.origin.x);
    assert!((f32::from(outline.size.width) - width).abs() < 0.5, "{outline:?}");
    assert!((f32::from(outline.size.height) - 2.0 * f32::from(one.size.height)).abs() < 0.5);
}
