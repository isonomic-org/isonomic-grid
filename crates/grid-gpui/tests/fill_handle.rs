// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fill handle in a headless window: dragged down or across, it
//! outlines the cells it would fill and fills them on release, as one
//! step of undo.

extern crate ui as gpui;

mod common;

use common::{click, keys, next_frames, open, settle, text};
use grid_interact::Cell;
use ui::{
    Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point,
    TestAppContext, VisualTestContext, px,
};

fn handle(cx: &mut VisualTestContext) -> Option<Point<Pixels>> {
    cx.debug_bounds("fill-handle").map(|bounds| bounds.center())
}

fn drag(cx: &mut VisualTestContext, from: Point<Pixels>, to: Point<Pixels>, up: bool) {
    let left = MouseButton::Left;
    cx.simulate_event(MouseDownEvent {
        position: from,
        button: left,
        click_count: 1,
        ..Default::default()
    });
    cx.simulate_event(MouseMoveEvent {
        position: to,
        pressed_button: Some(left),
        ..Default::default()
    });
    settle(cx);
    if up {
        cx.simulate_event(MouseUpEvent { position: to, button: left, ..Default::default() });
        settle(cx);
    }
}

#[track_caller]
fn near(at: Point<Pixels>, expected: Point<Pixels>) {
    let off = (at.x - expected.x).abs().max((at.y - expected.y).abs());
    assert!(off < px(1.), "{at:?} is not at {expected:?}");
}

#[ui::test]
fn dragging_the_handle_down_continues_the_series(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 10);
    // N holds 10, 9, 8, ...: set 1 and 3 to make a step of two.
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.set_cell_text(0, 2, "1", cx).unwrap();
            state.set_cell_text(1, 2, "3", cx).unwrap();
        })
    });
    click(&view, cx, 0, 2, Modifiers::none());
    click(&view, cx, 1, 2, Modifiers::shift());
    let from = handle(cx).expect("the handle is drawn on the selection's corner");
    let corner = view.read_with(cx, |view, _| view.cell_bounds(1, 2)).unwrap().bottom_right();
    assert!((from.x - corner.x).abs() < px(1.) && (from.y - corner.y).abs() < px(1.));
    let target = view.read_with(cx, |view, _| view.cell_bounds(4, 2)).unwrap().center();
    drag(cx, from, target, false);
    let outline = cx.debug_bounds("fill-preview").expect("the cells it would fill are outlined");
    let top_left = view.read_with(cx, |view, _| view.cell_bounds(0, 2)).unwrap().origin;
    let bottom_right = view.read_with(cx, |view, _| view.cell_bounds(4, 2)).unwrap();
    near(outline.origin, top_left);
    near(outline.bottom_right(), bottom_right.bottom_right());
    assert_eq!(text(&view, cx, 2, 2), "8", "nothing is filled before the release");
    cx.simulate_event(MouseUpEvent {
        position: target,
        button: MouseButton::Left,
        ..Default::default()
    });
    settle(cx);
    assert!(cx.debug_bounds("fill-preview").is_none());
    let filled: Vec<String> = (0..6).map(|row| text(&view, cx, row, 2)).collect();
    assert_eq!(filled, ["1", "3", "5", "7", "9", "5"]);
    let selection = view.read_with(cx, |view, cx| view.state().read(cx).selection().clone());
    let range = *selection.ranges.last().unwrap();
    assert_eq!((range.rows(), range.columns()), ((0, 4), (2, 2)), "the selection covers the fill");
    keys(cx, "secondary-z");
    assert_eq!(text(&view, cx, 4, 2), "6", "one undo takes the whole fill back");
    assert_eq!(text(&view, cx, 2, 2), "8");
}

#[ui::test]
fn dragging_across_copies_and_inside_does_nothing(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 10);
    click(&view, cx, 3, 0, Modifiers::none());
    let from = handle(cx).unwrap();
    // Let go inside the selection: nothing changes.
    let inside = view.read_with(cx, |view, _| view.cell_bounds(3, 0)).unwrap().center();
    drag(cx, from, inside, true);
    assert_eq!(text(&view, cx, 3, 1), "core");
    let from = handle(cx).unwrap();
    let right = view.read_with(cx, |view, _| view.cell_bounds(3, 1)).unwrap().center();
    drag(cx, from, right, true);
    assert_eq!(text(&view, cx, 3, 1), "row 000003", "one value is repeated across");
    let active = view.read_with(cx, |view, cx| view.state().read(cx).selection().active);
    assert_eq!(active, Cell { row: 3, column: 0 });
}

#[ui::test]
fn letting_go_away_from_the_cells_changes_nothing(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 10);
    let grid = view.read_with(cx, |view, _| view.bounds());
    let cell = view.read_with(cx, |view, _| view.cell_bounds(2, 1)).unwrap();
    let header = view.read_with(cx, |view, _| view.header_point(1)).unwrap();
    // On the vertical scrollbar, which lies over the cells' right side;
    // under the grid, on the status bar; and outside the window.
    let scrollbar = Point::new(grid.right() - px(2.), cell.center().y);
    let below = Point::new(cell.center().x, grid.bottom() + px(4.));
    let outside = Point::new(px(-20.), px(-20.));
    for away in [header, scrollbar, below, outside] {
        click(&view, cx, 2, 1, Modifiers::none());
        let before: Vec<String> = (0..10).map(|row| text(&view, cx, row, 1)).collect();
        let from = handle(cx).expect("the handle is drawn");
        let target = view.read_with(cx, |view, _| view.cell_bounds(6, 1)).unwrap().center();
        drag(cx, from, target, false);
        assert!(cx.debug_bounds("fill-preview").is_some(), "over a cell, the fill is outlined");
        drag_to(cx, away);
        assert!(cx.debug_bounds("fill-preview").is_none(), "away at {away:?}, no outline");
        cx.simulate_event(MouseUpEvent {
            position: away,
            button: MouseButton::Left,
            ..Default::default()
        });
        settle(cx);
        let after: Vec<String> = (0..10).map(|row| text(&view, cx, row, 1)).collect();
        assert_eq!(after, before, "let go at {away:?}, nothing is filled");
        assert!(!view.read_with(cx, |view, cx| view.state().read(cx).can_undo()));
        // The drag is over: moving over a cell afterwards outlines nothing.
        cx.simulate_mouse_move(target, None, Modifiers::default());
        settle(cx);
        assert!(cx.debug_bounds("fill-preview").is_none(), "the drag ended at {away:?}");
        assert!(handle(cx).is_some(), "the handle is offered again");
        let active = view.read_with(cx, |view, cx| view.state().read(cx).selection().active);
        assert_eq!(active, Cell { row: 2, column: 1 }, "the selection stays");
    }
}

fn drag_to(cx: &mut VisualTestContext, to: Point<Pixels>) {
    cx.simulate_event(MouseMoveEvent {
        position: to,
        pressed_button: Some(MouseButton::Left),
        ..Default::default()
    });
    settle(cx);
}

#[ui::test]
fn the_handle_hides_while_a_cell_is_edited(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 10);
    click(&view, cx, 2, 1, Modifiers::none());
    assert!(handle(cx).is_some());
    keys(cx, "enter");
    assert!(handle(cx).is_none());
    keys(cx, "escape");
    assert!(handle(cx).is_some());
}

#[ui::test]
fn the_outline_is_cut_to_the_rows_drawn(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 200);
    click(&view, cx, 0, 2, Modifiers::none());
    click(&view, cx, 6, 2, Modifiers::shift());
    let height = view.read_with(cx, |view, _| view.cell_bounds(0, 2)).unwrap().size.height;
    // Scroll the selection's first three rows out of sight.
    view.update(cx, |view, cx| {
        let y = f64::from(f32::from(height)) * 3.0;
        view.state().update(cx, |state, cx| state.scroll_to(0.0, y, cx));
    });
    next_frames(cx);
    let first = view.read_with(cx, |view, _| view.visible_rows().start);
    assert_eq!(first, 3, "rows 0 to 2 are off screen");
    let from = handle(cx).expect("the selection's corner is still on screen");
    let target = view.read_with(cx, |view, _| view.cell_bounds(9, 2)).unwrap().center();
    drag(cx, from, target, false);
    let outline = cx.debug_bounds("fill-preview").expect("the outline is drawn");
    let top = view.read_with(cx, |view, _| view.cell_bounds(3, 2)).unwrap();
    let bottom = view.read_with(cx, |view, _| view.cell_bounds(9, 2)).unwrap();
    near(outline.origin, top.origin);
    near(outline.bottom_right(), bottom.bottom_right());

    // Scrolled on while the handle is held, the outline keeps to the
    // rows drawn and does not cover the header.
    view.update(cx, |view, cx| {
        let y = f64::from(f32::from(height)) * 5.0;
        view.state().update(cx, |state, cx| state.scroll_to(0.0, y, cx));
    });
    next_frames(cx);
    let outline = cx.debug_bounds("fill-preview").expect("still outlined");
    let top = view.read_with(cx, |view, _| view.cell_bounds(5, 2)).unwrap();
    let bottom = view.read_with(cx, |view, _| view.cell_bounds(9, 2)).unwrap();
    near(outline.origin, top.origin);
    near(outline.bottom_right(), bottom.bottom_right());
    let header = view.read_with(cx, |view, _| view.header_point(2)).unwrap();
    assert!(outline.origin.y > header.y, "the header is left clear");

    // Scrolled back over rows already drawn, with no new text to
    // shape, the outline still follows.
    view.update(cx, |view, cx| {
        let y = f64::from(f32::from(height)) * 4.0;
        view.state().update(cx, |state, cx| state.scroll_to(0.0, y, cx));
    });
    next_frames(cx);
    let outline = cx.debug_bounds("fill-preview").expect("still outlined");
    let top = view.read_with(cx, |view, _| view.cell_bounds(4, 2)).unwrap();
    let bottom = view.read_with(cx, |view, _| view.cell_bounds(9, 2)).unwrap();
    near(outline.origin, top.origin);
    near(outline.bottom_right(), bottom.bottom_right());
}

#[ui::test]
fn the_handle_is_offered_on_the_last_row_and_column(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 200);
    click(&view, cx, 0, 0, Modifiers::none());
    keys(cx, "secondary-down end");
    let (corner, grid) = view.read_with(cx, |view, cx| {
        let at = view.state().read(cx).selection().active;
        (view.cell_bounds(at.row, at.column).unwrap().bottom_right(), view.bounds())
    });
    let last = view.read_with(cx, |view, cx| view.state().read(cx).selection().active);
    assert_eq!(last.row, 199, "the last row is active");
    let edge = grid.bottom_right();
    assert!(
        (corner.y - edge.y).abs() < px(1.) || (corner.x - edge.x).abs() < px(1.),
        "the corner {corner:?} lies on the grid's edge {edge:?}"
    );
    let at = handle(cx).expect("a corner on the grid's edge is still offered");
    near(at, corner);
}

#[ui::test]
fn escape_lets_go_of_the_handle_without_filling(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 10);
    click(&view, cx, 2, 1, Modifiers::none());
    let before: Vec<String> = (0..10).map(|row| text(&view, cx, row, 1)).collect();
    let from = handle(cx).unwrap();
    let target = view.read_with(cx, |view, _| view.cell_bounds(6, 1)).unwrap().center();
    drag(cx, from, target, false);
    assert!(cx.debug_bounds("fill-preview").is_some());
    keys(cx, "escape");
    assert!(cx.debug_bounds("fill-preview").is_none(), "the outline goes with the drag");
    drag_to(cx, target);
    assert!(cx.debug_bounds("fill-preview").is_none(), "moving on does not take it up again");
    cx.simulate_event(MouseUpEvent {
        position: target,
        button: MouseButton::Left,
        ..Default::default()
    });
    settle(cx);
    let after: Vec<String> = (0..10).map(|row| text(&view, cx, row, 1)).collect();
    assert_eq!(after, before, "nothing is filled");
    assert!(!view.read_with(cx, |view, cx| view.state().read(cx).can_undo()));
    let active = view.read_with(cx, |view, cx| view.state().read(cx).selection().active);
    assert_eq!(active, Cell { row: 2, column: 1 }, "the selection stays");
}
