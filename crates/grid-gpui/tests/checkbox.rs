// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Yes-or-no cells drawn as boxes: a press on the box flips the cell,
//! a press beside it only selects, and undo takes a flip back.

extern crate ui as gpui;

mod common;

use common::{active, keys, open_table, settle, text};
use grid_core::{ColumnSpec, ColumnType, Table, Value};
use grid_interact::Cell;
use ui::{Modifiers, MouseButton, MouseDownEvent, MouseUpEvent, TestAppContext, point, px};

fn table() -> Table {
    let specs = vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("done", "Done", ColumnType::Bool),
        ColumnSpec::new("locked", "Locked", ColumnType::Bool).read_only(true),
    ];
    let mut table = Table::new(specs);
    for (name, done) in [("a", Value::Bool(false)), ("b", Value::Bool(true)), ("c", Value::Null)] {
        table.push(&[Value::text(name), done, Value::Bool(false)]).unwrap();
    }
    table
}

#[ui::test]
fn a_press_on_the_box_flips_the_cell(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    let bounds = |row, column, cx: &mut ui::VisualTestContext| {
        view.read_with(cx, |view, _| view.cell_bounds(row, column)).unwrap()
    };
    // The box begins at the cell's padding, a few pixels in.
    let on_box = bounds(0, 1, cx).origin + point(px(8.), px(8.));
    cx.simulate_click(on_box, Modifiers::none());
    settle(cx);
    assert_eq!(text(&view, cx, 0, 1), "true");
    assert_eq!(active(&view, cx), Cell { row: 0, column: 1 });

    // A press past the box selects and changes nothing.
    let cell = bounds(1, 1, cx);
    let beside = cell.origin + point(cell.size.width - px(4.), cell.size.height - px(2.));
    cx.simulate_click(beside, Modifiers::none());
    settle(cx);
    assert_eq!(text(&view, cx, 1, 1), "true");
    assert_eq!(active(&view, cx), Cell { row: 1, column: 1 });

    // An empty cell becomes yes; Space flips it back.
    let on_box = bounds(2, 1, cx).origin + point(px(8.), px(8.));
    cx.simulate_click(on_box, Modifiers::none());
    settle(cx);
    assert_eq!(text(&view, cx, 2, 1), "true");
    keys(cx, "space");
    assert_eq!(text(&view, cx, 2, 1), "false");
    keys(cx, "secondary-z secondary-z");
    assert_eq!(text(&view, cx, 2, 1), "", "each flip is one step of undo");

    // A read-only column's box does not flip.
    let on_box = bounds(0, 2, cx).origin + point(px(8.), px(8.));
    cx.simulate_click(on_box, Modifiers::none());
    settle(cx);
    assert_eq!(text(&view, cx, 0, 2), "false");

    // With Shift the press extends the selection and flips nothing.
    let on_box = bounds(0, 1, cx).origin + point(px(8.), px(8.));
    cx.simulate_click(on_box, Modifiers::shift());
    settle(cx);
    assert_eq!(text(&view, cx, 0, 1), "true");
}

#[ui::test]
fn a_double_click_on_the_box_flips_it_once(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    let cell = view.read_with(cx, |view, _| view.cell_bounds(0, 1)).unwrap();
    let on_box = cell.origin + point(px(8.), px(8.));
    for click_count in [1, 2] {
        let button = MouseButton::Left;
        cx.simulate_event(MouseDownEvent {
            position: on_box,
            button,
            click_count,
            ..Default::default()
        });
        cx.simulate_event(MouseUpEvent {
            position: on_box,
            button,
            click_count,
            ..Default::default()
        });
        settle(cx);
    }
    assert_eq!(text(&view, cx, 0, 1), "true", "a double click is one flip");
    let editing = view.read_with(cx, |view, cx| view.state().read(cx).editing().is_some());
    assert!(!editing, "a double click on a box does not open an editor");
    keys(cx, "secondary-z");
    assert_eq!(text(&view, cx, 0, 1), "false", "and one step of undo");
    let more = view.read_with(cx, |view, cx| view.state().read(cx).can_undo());
    assert!(!more, "nothing else is left to undo");
}
