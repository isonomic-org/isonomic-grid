// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The column of row numbers before the cells: one-based view places,
//! as wide as the largest number, selecting rows by press, Shift, the
//! add key and drag, and every cell from the corner.

extern crate ui as gpui;

mod common;

use common::{open, settle};
use grid_core::{ColumnId, Condition, Value};
use grid_gpui::{AccessibleRole, GridView};
use grid_interact::{Cell, CellRange};
use ui::{
    CursorStyle, Entity, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, VisualTestContext,
};

fn show(view: &Entity<GridView>, cx: &mut VisualTestContext) {
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.set_row_numbers(true, cx)));
    settle(cx);
}

fn on_number(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    row: Option<usize>,
) -> Point<Pixels> {
    view.read_with(cx, |view, _| view.row_number_bounds(row)).expect("drawn").center()
}

fn press(view: &Entity<GridView>, cx: &mut VisualTestContext, row: Option<usize>, keys: Modifiers) {
    let at = on_number(view, cx, row);
    cx.simulate_click(at, keys);
    settle(cx);
}

fn ranges(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<CellRange> {
    view.read_with(cx, |view, cx| view.state().read(cx).selection().ranges.clone())
}

fn rows(top: usize, bottom: usize) -> CellRange {
    CellRange { anchor: Cell { row: top, column: 0 }, head: Cell { row: bottom, column: 2 } }
}

#[ui::test]
fn the_column_numbers_rows_from_one_and_moves_the_cells_right(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 30);
    let before = view.read_with(cx, |view, _| view.cell_bounds(0, 0)).unwrap();
    assert!(view.read_with(cx, |view, _| view.row_number_bounds(None)).is_none());
    show(&view, cx);
    let after = view.read_with(cx, |view, _| view.cell_bounds(0, 0)).unwrap();
    let slot = view.read_with(cx, |view, _| view.row_number_bounds(Some(0))).unwrap();
    assert!(after.origin.x > before.origin.x, "the cells start after the column");
    assert_eq!(slot.right(), after.origin.x);
    assert_eq!(slot.top(), after.top(), "level with its row");
    let drawn = view.read_with(cx, |view, _| view.drawn_row_numbers());
    assert_eq!(drawn[..3], [(0, 1), (1, 2), (2, 3)]);
    // With the boxes too, the numbers come first.
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.set_row_checkboxes(true, cx)));
    settle(cx);
    let number = view.read_with(cx, |view, _| view.row_number_bounds(Some(0))).unwrap();
    let check = view.read_with(cx, |view, _| view.row_checkbox_bounds(Some(0))).unwrap();
    assert_eq!(number.right(), check.left());
}

#[ui::test]
fn the_column_is_as_wide_as_the_largest_number(cx: &mut gpui::TestAppContext) {
    let (big, cx) = open(cx, 1_000_000);
    show(&big, cx);
    let width = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| view.row_number_bounds(Some(0))).unwrap().size.width
    };
    let seven = width(&big, cx);
    // Searched down to ten rows, two digits are room enough.
    big.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let query = grid_core::ViewQuery { search: "row 00000".into(), ..Default::default() };
            state.set_query(query, cx);
        })
    });
    settle(cx);
    assert_eq!(
        big.read_with(cx, |view, cx| view.state().read(cx).query().search.clone()),
        "row 00000"
    );
    let two = width(&big, cx);
    assert!(seven > two, "seven digits are wider than two: {seven:?} {two:?}");
    big.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.set_query(Default::default(), cx))
    });
    settle(cx);
    // Scrolled to the end, the last number is drawn whole.
    big.update(cx, |view, cx| view.state().update(cx, |s, cx| s.scroll_to(0.0, 1e12, cx)));
    settle(cx);
    let drawn = big.read_with(cx, |view, _| view.drawn_row_numbers());
    assert_eq!(drawn.last().map(|(_, n)| *n), Some(1_000_000));
}

#[ui::test]
fn a_press_selects_the_row_shift_extends_and_the_add_key_adds(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 20);
    show(&view, cx);
    press(&view, cx, Some(2), Modifiers::none());
    assert_eq!(ranges(&view, cx), [rows(2, 2)], "row 3 across every column");
    press(&view, cx, Some(5), Modifiers::shift());
    assert_eq!(ranges(&view, cx), [rows(2, 5)], "rows 3 to 6");
    let add = cx.update(|_, cx| Modifiers::secondary_key(cx));
    press(&view, cx, Some(9), add);
    assert_eq!(ranges(&view, cx), [rows(2, 5), rows(9, 9)]);
    // Assistive technology hears the rows selected.
    let said = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |view, cx| view.state().read(cx).rows_selected_text())
    };
    assert_eq!(said(&view, cx), None, "two ranges");
    press(&view, cx, Some(15), Modifiers::none());
    assert_eq!(said(&view, cx).as_deref(), Some("Row 16 selected"));
    press(&view, cx, Some(17), Modifiers::shift());
    assert_eq!(said(&view, cx).as_deref(), Some("Rows 16 to 18 selected"));
}

#[ui::test]
fn a_drag_down_the_numbers_selects_a_run(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 20);
    show(&view, cx);
    let from = on_number(&view, cx, Some(1));
    let to = on_number(&view, cx, Some(4));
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
    assert_eq!(view.read_with(cx, |view, cx| view.pointer_cursor(cx)), CursorStyle::PointingHand);
    cx.simulate_event(MouseUpEvent {
        position: to,
        button: left,
        click_count: 1,
        ..Default::default()
    });
    settle(cx);
    assert_eq!(ranges(&view, cx), [rows(1, 4)]);
}

#[ui::test]
fn the_corner_selects_every_cell(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 20);
    show(&view, cx);
    press(&view, cx, None, Modifiers::none());
    assert_eq!(ranges(&view, cx), [rows(0, 19)]);
}

#[ui::test]
fn numbers_are_view_places_and_group_rows_have_none(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 30);
    show(&view, cx);
    // Filtered: the rows kept are numbered from one.
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let apps = Condition::Equals(Value::text("apps"));
            assert!(state.set_column_filter(&ColumnId::new("team"), Some(apps), cx));
        })
    });
    settle(cx);
    let drawn = view.read_with(cx, |view, _| view.drawn_row_numbers());
    assert_eq!(drawn[..2], [(0, 1), (1, 2)]);
    let state = view.read_with(cx, |view, _| view.state().clone());
    let first = state.update(cx, |state, _| state.cell_text(0, 0));
    assert_eq!(first, "row 000001", "the first row kept, numbered 1");
    // Grouped: group rows show no number.
    state.update(cx, |state, cx| {
        state.clear_filters(cx);
        state.group_by(vec![ColumnId::new("team")], cx);
    });
    settle(cx);
    assert_eq!(state.update(cx, |state, _| state.row_number(0)), None, "a group row");
    assert_eq!(state.update(cx, |state, _| state.row_number(1)), Some(2));
    let drawn = view.read_with(cx, |view, _| view.drawn_row_numbers());
    assert!(drawn.iter().all(|(row, _)| *row != 0));
}

#[ui::test]
fn numbers_are_row_headers_for_assistive_technology(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 10);
    show(&view, cx);
    press(&view, cx, Some(4), Modifiers::none());
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    settle(cx);
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let header = (nodes.iter())
        .find(|node| node.role == AccessibleRole::RowHeader && node.row == Some(4))
        .expect("a row header for row 5");
    assert_eq!(header.label, "Row 5");
    assert!(header.selected);
    let corner =
        nodes.iter().find(|node| node.role == AccessibleRole::RowHeader && node.row.is_none());
    assert_eq!(corner.map(|node| node.label.as_str()), Some("Select all"));
    let first = nodes.iter().position(|node| node.row == Some(4)).unwrap();
    assert_eq!(nodes[first].role, AccessibleRole::RowHeader, "before its row's cells");
}

#[ui::test]
fn hovering_a_number_shows_the_pointing_hand(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 10);
    show(&view, cx);
    let at = on_number(&view, cx, Some(3));
    cx.simulate_event(MouseMoveEvent { position: at, ..Default::default() });
    settle(cx);
    assert_eq!(view.read_with(cx, |view, cx| view.pointer_cursor(cx)), CursorStyle::PointingHand);
    let corner = on_number(&view, cx, None);
    cx.simulate_event(MouseMoveEvent { position: corner, ..Default::default() });
    settle(cx);
    assert_eq!(view.read_with(cx, |view, cx| view.pointer_cursor(cx)), CursorStyle::PointingHand);
}

#[ui::test]
fn a_drag_held_past_the_bottom_scrolls_and_selects_further(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 200);
    show(&view, cx);
    let from = on_number(&view, cx, Some(0));
    let grid = view.read_with(cx, |view, _| view.bounds());
    let out = ui::point(from.x, grid.bottom() + ui::px(40.));
    let left = MouseButton::Left;
    cx.simulate_event(MouseDownEvent {
        position: from,
        button: left,
        click_count: 1,
        ..Default::default()
    });
    cx.simulate_event(MouseMoveEvent {
        position: out,
        pressed_button: Some(left),
        ..Default::default()
    });
    for _ in 0..5 {
        common::next_frames(cx);
    }
    let first = view.read_with(cx, |view, _| view.visible_rows().start);
    assert!(first > 0, "the grid scrolled down while the drag was held");
    let held = ranges(&view, cx);
    let last = held.last().map_or(0, |range| range.head.row);
    assert!(last > first, "the run reaches row {last}, past the first row drawn, {first}");
    assert_eq!(held.last().map(|range| range.anchor), Some(Cell { row: 0, column: 0 }));
    cx.simulate_event(MouseUpEvent {
        position: out,
        button: left,
        click_count: 1,
        ..Default::default()
    });
    settle(cx);
    // Let go, it scrolls no further.
    common::next_frames(cx);
    let now = view.read_with(cx, |view, _| view.visible_rows().start);
    common::next_frames(cx);
    assert_eq!(view.read_with(cx, |view, _| view.visible_rows().start), now);
}

#[ui::test]
fn the_row_handle_sits_in_the_active_rows_number(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 10);
    show(&view, cx);
    let cell = view.read_with(cx, |view, _| view.cell_bounds(1, 1)).unwrap().center();
    cx.simulate_click(cell, Modifiers::none());
    settle(cx);
    let number = view.read_with(cx, |view, _| view.row_number_bounds(Some(1))).unwrap();
    let handle = cx.debug_bounds("row-handle").expect("the handle is drawn");
    assert_eq!(handle.origin, number.origin, "at the number's left edge");
    assert!(handle.right() < number.right(), "inside the number");
    // Dragging it moves the row, and does not select a run of rows.
    let left = MouseButton::Left;
    let from = handle.center();
    cx.simulate_event(MouseDownEvent {
        position: from,
        button: left,
        click_count: 1,
        ..Default::default()
    });
    settle(cx);
    let below = view.read_with(cx, |view, _| view.cell_bounds(4, 1)).unwrap();
    let to = ui::point(below.center().x, below.bottom() - below.size.height / 4.);
    cx.simulate_event(MouseMoveEvent {
        position: to,
        pressed_button: Some(left),
        ..Default::default()
    });
    settle(cx);
    cx.simulate_event(MouseUpEvent {
        position: to,
        button: left,
        click_count: 1,
        ..Default::default()
    });
    settle(cx);
    let name = |cx: &mut VisualTestContext, row| common::text(&view, cx, row, 0);
    assert_eq!(name(cx, 4), "row 000001", "row 1 went below row 4");
    assert_eq!(name(cx, 1), "row 000002");
}
