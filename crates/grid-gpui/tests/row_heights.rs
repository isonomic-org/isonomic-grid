// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rows resized by dragging the bottom edge of their number, by keys and
//! by the host: the height is held by row ID, follows the row through a
//! sort, applies to every selected row, goes back on Escape, and a double
//! click fits the row again.

extern crate ui as gpui;

mod common;

use common::{keys, open, settle};
use grid_core::{Direction, RowId, SortKey, ViewQuery};
use grid_gpui::{GridEvent, GridView, MOST_ROW_REMS};
use ui::{
    CursorStyle, Entity, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, VisualTestContext, point, px,
};

fn show(view: &Entity<GridView>, cx: &mut VisualTestContext) {
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.set_row_numbers(true, cx)));
    settle(cx);
}

/// A point on the bottom edge of a row's number.
fn edge(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize) -> Point<Pixels> {
    let slot = view.read_with(cx, |view, _| view.row_number_bounds(Some(row))).expect("drawn");
    point(slot.center().x, slot.bottom())
}

fn height(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize) -> f32 {
    f32::from(view.read_with(cx, |view, _| view.cell_bounds(row, 0)).expect("drawn").size.height)
}

fn press_at(cx: &mut VisualTestContext, at: Point<Pixels>, clicks: usize) {
    let button = MouseButton::Left;
    cx.simulate_event(MouseDownEvent {
        position: at,
        button,
        click_count: clicks,
        ..Default::default()
    });
    settle(cx);
}

fn move_held(cx: &mut VisualTestContext, to: Point<Pixels>) {
    let held = Some(MouseButton::Left);
    cx.simulate_event(MouseMoveEvent { position: to, pressed_button: held, ..Default::default() });
    settle(cx);
}

fn release(cx: &mut VisualTestContext, at: Point<Pixels>) {
    let button = MouseButton::Left;
    cx.simulate_event(MouseUpEvent { position: at, button, click_count: 1, ..Default::default() });
    settle(cx);
}

fn drag(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize, by: f32) {
    let from = edge(view, cx, row);
    press_at(cx, from, 1);
    move_held(cx, from + point(px(0.), px(by)));
    release(cx, from + point(px(0.), px(by)));
}

fn id(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize) -> RowId {
    view.update(cx, |view, cx| view.state().update(cx, |s, _| s.row_id(row))).unwrap()
}

#[ui::test]
fn dragging_a_rows_edge_down_makes_it_taller(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 30);
    show(&view, cx);
    let before = height(&view, cx, 3);
    let below = view.read_with(cx, |view, _| view.cell_bounds(4, 0)).unwrap().top();
    drag(&view, cx, 3, 20.0);
    assert_eq!(height(&view, cx, 3), before + 20.0);
    assert_eq!(height(&view, cx, 2), before, "the others keep theirs");
    let moved = view.read_with(cx, |view, _| view.cell_bounds(4, 0)).unwrap().top();
    assert_eq!(moved, below + px(20.), "the rows below move down");
    // The number, its row header, is as tall as the row.
    let number = view.read_with(cx, |view, _| view.row_number_bounds(Some(3))).unwrap();
    assert_eq!(f32::from(number.size.height), before + 20.0);
    let row = id(&view, cx, 3);
    let rems = view.read_with(cx, |view, cx| view.state().read(cx).row_height(row)).unwrap();
    assert!(rems > 0.0);
    // One entry, for the one row.
    assert_eq!(view.read_with(cx, |view, cx| view.state().read(cx).row_heights().len()), 1);
}

#[ui::test]
fn the_edge_shows_the_row_resize_cursor_and_rows_cannot_go_below_the_density(
    cx: &mut gpui::TestAppContext,
) {
    let (view, cx) = open(cx, 30);
    show(&view, cx);
    let at = edge(&view, cx, 2);
    cx.simulate_event(MouseMoveEvent { position: at, ..Default::default() });
    settle(cx);
    assert_eq!(view.read_with(cx, |view, cx| view.pointer_cursor(cx)), CursorStyle::ResizeRow);
    let mark = cx.debug_bounds("row-edge").expect("the edge is marked under the pointer");
    assert!((mark.center().y - at.y).abs() <= px(2.));
    // The middle of a number still selects its row.
    let middle = view.read_with(cx, |view, _| view.row_number_bounds(Some(2))).unwrap().center();
    cx.simulate_event(MouseMoveEvent { position: middle, ..Default::default() });
    settle(cx);
    assert_eq!(view.read_with(cx, |view, cx| view.pointer_cursor(cx)), CursorStyle::PointingHand);
    assert!(cx.debug_bounds("row-edge").is_none());
    // Dragged far up, the row stays at the density's height.
    let before = height(&view, cx, 2);
    press_at(cx, at, 1);
    assert_eq!(view.read_with(cx, |view, cx| view.pointer_cursor(cx)), CursorStyle::ResizeRow);
    move_held(cx, at - point(px(0.), px(200.)));
    assert_eq!(height(&view, cx, 2), before);
    release(cx, at);
}

#[ui::test]
fn the_height_follows_its_row_through_a_sort(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 30);
    show(&view, cx);
    let row = id(&view, cx, 3);
    let base = height(&view, cx, 0);
    drag(&view, cx, 3, 20.0);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let sort = vec![SortKey {
                column: grid_core::ColumnId::new("n"),
                direction: Direction::Ascending,
            }];
            state.set_query(ViewQuery { sort, ..Default::default() }, cx);
        })
    });
    settle(cx);
    // Thirty rows counted down: row 3 is now 26th.
    assert_eq!(id(&view, cx, 26), row);
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.scroll_to(0.0, 1e6, cx)));
    settle(cx);
    assert_eq!(height(&view, cx, 26), base + 20.0);
    assert_eq!(height(&view, cx, 3), base);
}

#[ui::test]
fn escape_mid_drag_puts_the_height_back(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 30);
    show(&view, cx);
    let before = height(&view, cx, 3);
    let from = edge(&view, cx, 3);
    press_at(cx, from, 1);
    move_held(cx, from + point(px(0.), px(30.)));
    assert_eq!(height(&view, cx, 3), before + 30.0);
    keys(cx, "escape");
    assert_eq!(height(&view, cx, 3), before);
    // The drag is over: moving on changes nothing.
    move_held(cx, from + point(px(0.), px(50.)));
    assert_eq!(height(&view, cx, 3), before);
    release(cx, from);
    assert!(view.read_with(cx, |view, cx| view.state().read(cx).row_heights().is_empty()));
}

#[ui::test]
fn dragging_one_of_several_selected_rows_resizes_them_all(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 30);
    show(&view, cx);
    let before = height(&view, cx, 2);
    // Rows 2 to 4, by their numbers.
    let number = |view: &Entity<GridView>, cx: &mut VisualTestContext, row| {
        view.read_with(cx, |view, _| view.row_number_bounds(Some(row))).unwrap().center()
    };
    let (two, four) = (number(&view, cx, 2), number(&view, cx, 4));
    cx.simulate_click(two, Modifiers::none());
    settle(cx);
    cx.simulate_click(four, Modifiers::shift());
    settle(cx);
    drag(&view, cx, 3, 10.0);
    for row in 2..=4 {
        assert_eq!(height(&view, cx, row), before + 10.0, "row {row}");
    }
    assert_eq!(height(&view, cx, 5), before);
    // With every row selected, one height for all, kept as one number.
    keys(cx, "secondary-a");
    drag(&view, cx, 0, 6.0);
    assert_eq!(height(&view, cx, 9), before + 6.0);
    let state = view.read_with(cx, |view, cx| {
        let state = view.state().read(cx);
        (state.row_heights().len(), state.every_row_height().is_some())
    });
    assert_eq!(state, (0, true));
}

#[ui::test]
fn a_double_click_on_the_edge_fits_the_row_again(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 30);
    show(&view, cx);
    let before = height(&view, cx, 3);
    drag(&view, cx, 3, 20.0);
    let at = edge(&view, cx, 3);
    press_at(cx, at, 2);
    release(cx, at);
    assert_eq!(height(&view, cx, 3), before);
}

#[ui::test]
fn keys_resize_the_active_row_and_say_how_tall(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 30);
    let said = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let state = view.read_with(cx, |view, _| view.state().clone());
    let heard = said.clone();
    cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &GridEvent, _| {
            if let GridEvent::Notice(text) = event {
                heard.borrow_mut().push(text.clone());
            }
        })
        .detach()
    });
    let before = height(&view, cx, 0);
    keys(cx, "alt-shift-down");
    let taller = height(&view, cx, 0);
    assert!(taller > before);
    assert_eq!(said.borrow().last().unwrap(), &format!("Row 1 is {taller} pixels tall"));
    keys(cx, "alt-shift-up");
    keys(cx, "alt-shift-up");
    assert_eq!(height(&view, cx, 0), before, "no shorter than the density's height");
}

#[ui::test]
fn heights_are_held_by_row_id_and_bad_ones_change_nothing(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 1_000_000);
    let base = height(&view, cx, 0);
    let first = id(&view, cx, 0).0;
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            for row in 0..10 {
                state.set_row_height(RowId(first + row * 1000), Some(3.0), cx);
            }
            state.set_row_height(RowId(first + 1), Some(f32::NAN), cx);
            state.set_row_height(RowId(first + 2), Some(-4.0), cx);
            state.set_row_height(RowId(first + 5), Some(1e9), cx);
        })
    });
    settle(cx);
    let (count, most) = view.read_with(cx, |view, cx| {
        let state = view.state().read(cx);
        (state.row_heights().len(), state.row_height(RowId(first + 5)))
    });
    assert_eq!(count, 11, "ten rows and the one cut to the most");
    assert_eq!(most, Some(MOST_ROW_REMS));
    assert!(height(&view, cx, 0) > base);
    assert_eq!(height(&view, cx, 1), base, "a height that is not a number is ignored");
    // Saved with the view and read back.
    let saved = view.update(cx, |view, cx| view.state().update(cx, |s, _| s.view_state()));
    assert_eq!(saved.row_heights.len(), 11);
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.clear_row_heights(cx)));
    settle(cx);
    assert_eq!(height(&view, cx, 0), base);
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| _ = s.set_view_state(&saved, cx)));
    settle(cx);
    assert!(height(&view, cx, 0) > base);
}

#[ui::test]
fn a_pinned_row_resizes_too(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 30);
    show(&view, cx);
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.pin_rows(1, 0, cx)));
    settle(cx);
    let before = height(&view, cx, 0);
    drag(&view, cx, 0, 12.0);
    assert_eq!(height(&view, cx, 0), before + 12.0);
    let next = view.read_with(cx, |view, _| view.cell_bounds(1, 0)).unwrap().top();
    let pinned = view.read_with(cx, |view, _| view.cell_bounds(0, 0)).unwrap().bottom();
    assert_eq!(next, pinned, "the scrolling rows start under it");
}
