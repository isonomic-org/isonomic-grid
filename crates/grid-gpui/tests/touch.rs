// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Touch in headless windows: a pan scrolls, a tap makes a cell
//! active, a long press opens the menu, and stray numbers are ignored.

extern crate ui as gpui;

mod common;

use std::time::Duration;

use common::{active, open, settle};
use grid_gpui::GridView;
use ui::{
    Entity, Pixels, Point, TestAppContext, TouchEvent, TouchId, TouchPhase, VisualTestContext,
    point, px,
};

fn touch(cx: &mut VisualTestContext, id: u64, phase: TouchPhase, at: Point<Pixels>) {
    cx.simulate_event(TouchEvent { id: TouchId(id), phase, position: at, ..Default::default() });
}

fn cell_top(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize) -> f32 {
    f32::from(view.read_with(cx, |view, _| view.cell_bounds(row, 0)).unwrap().origin.y)
}

#[ui::test]
fn a_pan_upward_scrolls_down_by_as_much(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 500);
    let before = cell_top(&view, cx, 20);
    let start = view.read_with(cx, |view, _| view.cell_bounds(8, 0)).unwrap().center();
    touch(cx, 1, TouchPhase::Started, start);
    for step in 1..=20 {
        cx.executor().advance_clock(Duration::from_millis(16));
        touch(cx, 1, TouchPhase::Moved, start - point(px(0.), px(10. * step as f32)));
    }
    settle(cx);
    let after = cell_top(&view, cx, 20);
    // The finger moved 200 px; the rows followed it, as far.
    assert!((before - after - 200.0).abs() < 1.0, "moved {}", before - after);
    touch(cx, 1, TouchPhase::Cancelled, start - point(px(0.), px(200.)));
    settle(cx);
}

#[ui::test]
fn a_tap_on_row_three_makes_it_active(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 50);
    let at = view.read_with(cx, |view, _| view.cell_bounds(3, 1)).unwrap().center();
    touch(cx, 1, TouchPhase::Started, at);
    touch(cx, 1, TouchPhase::Ended, at);
    settle(cx);
    let cell = active(&view, cx);
    assert_eq!((cell.row, cell.column), (3, 1));
}

#[ui::test]
fn a_long_press_opens_the_menu_for_its_cell(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 50);
    let at = view.read_with(cx, |view, _| view.cell_bounds(4, 2)).unwrap().center();
    touch(cx, 1, TouchPhase::Started, at);
    settle(cx);
    // While the finger rests, the cell shows as pressed.
    assert_eq!(view.read_with(cx, |view, _| view.touched_cell()), Some((4, 2)));
    cx.executor().advance_clock(Duration::from_millis(600));
    settle(cx);
    assert!(view.read_with(cx, |view, _| view.is_key_menu_open()), "the menu opened");
    let cell = active(&view, cx);
    assert_eq!((cell.row, cell.column), (4, 2), "the cell held is selected");
    assert_eq!(view.read_with(cx, |view, _| view.touched_cell()), None);
    touch(cx, 1, TouchPhase::Ended, at);
    settle(cx);
}

#[ui::test]
fn touches_at_stray_numbers_are_ignored(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 50);
    let before = active(&view, cx);
    let nowhere = point(px(f32::NAN), px(f32::NAN));
    touch(cx, 1, TouchPhase::Started, nowhere);
    touch(cx, 1, TouchPhase::Moved, point(px(f32::INFINITY), px(0.)));
    touch(cx, 1, TouchPhase::Ended, nowhere);
    settle(cx);
    assert_eq!(active(&view, cx), before);
    assert!(cell_top(&view, cx, 0).is_finite());
}

#[ui::test]
fn a_pan_that_starts_on_the_titles_scrolls_across_only(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 500);
    cx.simulate_resize(ui::size(px(240.), px(400.)));
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| (0..3).for_each(|at| state.set_width(at, 12.0, cx)))
    });
    settle(cx);
    // On the second title, inside the window.
    let title = view.read_with(cx, |view, _| view.header_point(1)).unwrap();
    let second = view.read_with(cx, |view, _| view.cell_bounds(5, 1)).unwrap();
    let start = point(second.origin.x + px(20.), title.y);
    let (top, left) = {
        let cell = view.read_with(cx, |view, _| view.cell_bounds(5, 1)).unwrap();
        (f32::from(cell.origin.y), f32::from(cell.origin.x))
    };
    let pan = |cx: &mut VisualTestContext, id: u64, by: Point<Pixels>| {
        touch(cx, id, TouchPhase::Started, start);
        for step in 1..=10 {
            cx.executor().advance_clock(Duration::from_millis(16));
            touch(cx, id, TouchPhase::Moved, start - point(by.x * step as f32, by.y * step as f32));
        }
        settle(cx);
        touch(cx, id, TouchPhase::Cancelled, start);
        settle(cx);
    };
    // Mostly down from the titles: the rows stay where they are.
    pan(cx, 1, point(px(2.), px(10.)));
    let cell = view.read_with(cx, |view, _| view.cell_bounds(5, 1)).unwrap();
    assert_eq!(f32::from(cell.origin.y), top, "no vertical scroll from the titles");
    // Across from the titles: the columns move.
    pan(cx, 2, point(px(10.), px(2.)));
    let cell = view.read_with(cx, |view, _| view.cell_bounds(5, 1)).unwrap();
    assert_eq!(f32::from(cell.origin.y), top);
    assert!(f32::from(cell.origin.x) < left, "it scrolled across");
}
