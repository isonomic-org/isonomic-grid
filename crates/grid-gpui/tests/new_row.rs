// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The new-row line under the body.

extern crate ui as gpui;

mod common;

use common::{active, keys, open, open_table, settle, text};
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
