// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fill handle in a headless window: dragged down or across, it
//! outlines the cells it would fill and fills them on release, as one
//! step of undo.

extern crate ui as gpui;

mod common;

use common::{click, keys, open, settle, text};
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
    assert!(cx.debug_bounds("fill-preview").is_some(), "the cells it would fill are outlined");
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
fn the_handle_hides_while_a_cell_is_edited(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 10);
    click(&view, cx, 2, 1, Modifiers::none());
    assert!(handle(cx).is_some());
    keys(cx, "enter");
    assert!(handle(cx).is_none());
    keys(cx, "escape");
    assert!(handle(cx).is_some());
}
