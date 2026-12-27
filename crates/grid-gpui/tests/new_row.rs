// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The new-row line under the body.

extern crate ui as gpui;

mod common;

use common::{active, keys, next_frames, open, open_table, settle, text};
use grid_core::{ColumnSpec, ColumnType, Table};
use grid_gpui::{GridEvent, GridView};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

fn rows(view: &Entity<GridView>, cx: &mut VisualTestContext) -> usize {
    view.update(cx, |view, cx| view.state().update(cx, |state, _| state.row_count()))
}

fn press_line(cx: &mut VisualTestContext) {
    let line = cx.debug_bounds("grid-new-row").expect("the new-row line");
    cx.simulate_mouse_move(line.center(), None, Modifiers::none());
    cx.simulate_click(line.center(), Modifiers::none());
    settle(cx);
}

#[ui::test]
fn the_line_adds_a_row_at_the_end_to_type_into(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    assert!(cx.debug_bounds("grid-new-row").is_none(), "off until the host asks");
    view.update(cx, |view, cx| view.set_new_row_line(true, cx));
    settle(cx);
    assert!(view.read_with(cx, |view, _| view.new_row_line()));
    press_line(cx);
    assert_eq!(rows(&view, cx), 4);
    assert_eq!(active(&view, cx).row, 3, "the new row is active");
    // What is typed next goes in it.
    cx.simulate_input("mine");
    keys(cx, "enter");
    assert_eq!(text(&view, cx, 3, 0), "mine");
    // Adding the row is one step of undo, and typing another.
    keys(cx, "secondary-z secondary-z");
    assert_eq!(rows(&view, cx), 3);
    keys(cx, "secondary-shift-z");
    assert_eq!(rows(&view, cx), 4);
}

#[ui::test]
fn a_sorted_view_shows_the_new_row_where_the_sort_puts_it(cx: &mut TestAppContext) {
    // n counts down, so sorted by n ascending the last row comes first;
    // the new row's n is empty and nulls sort last.
    let (view, cx) = open(cx, 3);
    view.update(cx, |view, cx| {
        view.set_new_row_line(true, cx);
        view.state().update(cx, |state, cx| state.sort_by(2, cx));
    });
    settle(cx);
    press_line(cx);
    assert_eq!(rows(&view, cx), 4);
    assert_eq!(active(&view, cx).row, 3);
    assert_eq!(text(&view, cx, 0, 2), "1");
}

#[ui::test]
fn a_read_only_table_does_not_add_from_the_line(cx: &mut TestAppContext) {
    let specs = vec![ColumnSpec::new("name", "Name", ColumnType::Text).read_only(true)];
    let mut table = Table::new(specs);
    table.push(&[grid_core::Value::text("only")]).unwrap();
    let (view, cx) = open_table(cx, table);
    view.update(cx, |view, cx| view.set_new_row_line(true, cx));
    settle(cx);
    press_line(cx);
    assert_eq!(rows(&view, cx), 1);
    // Asked directly, the state refuses with the reason.
    let seen = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let events = seen.clone();
    let state = view.read_with(cx, |view, _| view.state().clone());
    cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &GridEvent, _| events.borrow_mut().push(event.clone()))
            .detach()
    });
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.add_row_at_end(cx)));
    settle(cx);
    assert!(seen.borrow().iter().any(|event| matches!(event, GridEvent::Refused(_))));
    assert_eq!(rows(&view, cx), 1);
}

#[ui::test]
fn the_line_is_the_row_after_the_last_while_the_rows_fit(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    view.update(cx, |view, cx| view.set_new_row_line(true, cx));
    settle(cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    settle(cx);
    let line = cx.debug_bounds("grid-new-row").expect("the new-row line");
    let last = view.read_with(cx, |view, _| view.cell_bounds(2, 0)).unwrap();
    assert!((line.top() - last.bottom()).abs() < ui::px(1.0), "{line:?} under {last:?}");
    press_line(cx);
    assert_eq!(rows(&view, cx), 4);
    next_frames(cx);
    // It moves down with the new last row.
    let line = cx.debug_bounds("grid-new-row").unwrap();
    let last = view.read_with(cx, |view, _| view.cell_bounds(3, 0)).unwrap();
    assert!((line.top() - last.bottom()).abs() < ui::px(1.0), "{line:?} under {last:?}");
}

#[ui::test]
fn once_the_rows_fill_the_body_the_line_stays_under_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 500);
    view.update(cx, |view, cx| view.set_new_row_line(true, cx));
    settle(cx);
    cx.update(|window, cx| window.draw(cx).clear(cx));
    settle(cx);
    let line = cx.debug_bounds("grid-new-row").expect("the new-row line");
    let first = view.read_with(cx, |view, _| view.cell_bounds(0, 0)).unwrap();
    let last = view.read_with(cx, |view, _| view.cell_bounds(499, 0)).unwrap();
    assert!(line.top() > first.bottom() && line.top() < last.top(), "{line:?}");
    press_line(cx);
    assert_eq!(rows(&view, cx), 501);
    assert_eq!(active(&view, cx).row, 500);
}
