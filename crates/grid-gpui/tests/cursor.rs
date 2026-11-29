// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The cursor over the grid: what each part does under the pointer.

extern crate ui as gpui;

mod common;

use common::{keys, open, settle};
use grid_core::ColumnId;
use grid_gpui::GridView;
use ui::{
    CursorStyle, Entity, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels, Point,
    TestAppContext, VisualTestContext, point, px,
};

fn hover(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_event(MouseMoveEvent { position: at, ..Default::default() });
    settle(cx);
}

fn cursor(view: &Entity<GridView>, cx: &mut VisualTestContext) -> CursorStyle {
    view.read_with(cx, |view, cx| view.pointer_cursor(cx))
}

fn cell(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize) -> Point<Pixels> {
    let bounds = view.read_with(cx, |view, _| view.cell_bounds(row, 0)).unwrap();
    bounds.origin + point(px(8.), px(6.))
}

#[ui::test]
fn each_part_of_the_grid_shows_what_a_press_does(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 20);
    let header = view.read_with(cx, |view, _| view.header_point(1)).unwrap();
    hover(cx, header);
    assert_eq!(cursor(&view, cx), CursorStyle::PointingHand, "a header sorts");

    let edge = view.read_with(cx, |view, _| view.header_edge(0)).unwrap();
    hover(cx, edge);
    assert_eq!(cursor(&view, cx), CursorStyle::ResizeColumn, "an edge resizes");

    let at = cell(&view, cx, 3);
    hover(cx, at);
    assert_eq!(cursor(&view, cx), CursorStyle::Arrow, "a cell selects");

    // Editing a cell makes it text.
    let left = MouseButton::Left;
    cx.simulate_event(MouseDownEvent {
        position: at,
        button: left,
        click_count: 1,
        ..Default::default()
    });
    cx.simulate_event(MouseUpEvent {
        position: at,
        button: left,
        click_count: 1,
        ..Default::default()
    });
    keys(cx, "enter");
    hover(cx, at);
    assert_eq!(cursor(&view, cx), CursorStyle::IBeam, "the cell being edited takes text");
    keys(cx, "escape");
    hover(cx, at);
    assert_eq!(cursor(&view, cx), CursorStyle::Arrow);
}

#[ui::test]
fn a_held_header_closes_the_hand_once_it_moves(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 20);
    let from = view.read_with(cx, |view, _| view.header_point(0)).unwrap();
    let left = MouseButton::Left;
    cx.simulate_event(MouseDownEvent {
        position: from,
        button: left,
        click_count: 1,
        ..Default::default()
    });
    settle(cx);
    assert_eq!(cursor(&view, cx), CursorStyle::PointingHand, "pressed, not yet moved");
    let to = view.read_with(cx, |view, _| view.header_point(2)).unwrap();
    cx.simulate_event(MouseMoveEvent {
        position: to,
        pressed_button: Some(left),
        ..Default::default()
    });
    settle(cx);
    assert_eq!(cursor(&view, cx), CursorStyle::ClosedHand, "moving the column");
    cx.simulate_event(MouseUpEvent { position: to, button: left, ..Default::default() });
    settle(cx);
    hover(cx, to);
    assert_eq!(cursor(&view, cx), CursorStyle::PointingHand);
}

#[ui::test]
fn a_group_row_shows_the_hand(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 20);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.group_by(vec![ColumnId::new("team")], cx))
    });
    settle(cx);
    let at = cell(&view, cx, 0);
    hover(cx, at);
    assert_eq!(cursor(&view, cx), CursorStyle::PointingHand, "a press opens the group");
}
