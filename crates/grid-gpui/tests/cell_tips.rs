// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cell tooltips: a cut cell shows its full text when the pointer
//! rests on it, a cell that fits or is empty none; keys, presses,
//! scrolling and changes take it away; a host's rule turns tips off or
//! gives its own text.

extern crate ui as gpui;

mod common;

use std::time::Duration;

use common::{keys, open_table, settle};
use grid_core::{ColumnSpec, ColumnType, RowId, Table, Value};
use grid_gpui::{CellTip, GridView};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

const LONG: usize = 300;

fn table() -> Table {
    let specs = vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new(
            "a heading much too long to fit in its column",
            "A heading much too long to fit in its column",
            ColumnType::Text,
        ),
    ];
    let mut table = Table::new(specs);
    let long = "word ".repeat(LONG / 5);
    let huge = "x".repeat(1 << 20);
    for name in [long.as_str(), "abc", huge.as_str()] {
        table.push(&[Value::text(name), Value::Null]).unwrap();
    }
    table
}

fn open(cx: &mut TestAppContext) -> (Entity<GridView>, &mut VisualTestContext) {
    let (view, cx) = open_table(cx, table());
    view.update(cx, |view, cx| {
        view.set_cell_tooltips(true, cx);
        view.state().update(cx, |state, cx| {
            state.set_width(0, 10.0, cx);
            state.set_width(1, 6.0, cx);
        })
    });
    settle(cx);
    (view, cx)
}

fn rest_on(view: &Entity<GridView>, cx: &mut VisualTestContext, row: Option<usize>, column: usize) {
    let at = match row {
        Some(row) => view.read_with(cx, |view, _| view.cell_bounds(row, column)).unwrap().center(),
        None => view.read_with(cx, |view, _| view.header_point(column)).unwrap(),
    };
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.executor().advance_clock(Duration::from_secs(2));
    settle(cx);
}

fn tip(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |view, _| view.tooltip_text())
}

#[ui::test]
fn a_cut_cell_shows_its_text_and_a_fitting_one_none(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    rest_on(&view, cx, Some(0), 0);
    let text = tip(&view, cx).expect("a tooltip on the cut cell");
    assert_eq!(text.trim_end().len(), "word ".repeat(LONG / 5).trim_end().len());
    rest_on(&view, cx, Some(1), 0);
    assert_eq!(tip(&view, cx), None, "abc fits");
    rest_on(&view, cx, Some(0), 1);
    assert_eq!(tip(&view, cx), None, "a null cell has none");
}

#[ui::test]
fn a_cut_title_shows_its_full_title(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    rest_on(&view, cx, None, 1);
    assert_eq!(tip(&view, cx).as_deref(), Some("A heading much too long to fit in its column"));
}

#[ui::test]
fn a_key_or_a_press_takes_it_away(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    rest_on(&view, cx, Some(0), 0);
    assert!(tip(&view, cx).is_some());
    keys(cx, "down");
    assert_eq!(tip(&view, cx), None);
    rest_on(&view, cx, Some(2), 0);
    assert!(tip(&view, cx).is_some());
    let at = view.read_with(cx, |view, _| view.cell_bounds(2, 0)).unwrap().center();
    cx.simulate_click(at, Modifiers::none());
    settle(cx);
    assert_eq!(tip(&view, cx), None);
    rest_on(&view, cx, Some(2), 0);
    assert!(tip(&view, cx).is_some());
    cx.simulate_event(ui::ScrollEvent {
        position: at,
        delta: ui::ScrollDelta::Pixels(ui::point(ui::px(0.), ui::px(10.))),
        ..Default::default()
    });
    settle(cx);
    assert_eq!(tip(&view, cx), None, "a scroll takes it away");
}

#[ui::test]
fn a_huge_value_is_cut_to_the_painted_length(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    rest_on(&view, cx, Some(2), 0);
    let text = tip(&view, cx).expect("a tooltip");
    assert!(text.chars().count() <= 2_001);
    assert!(text.ends_with('…'));
}

#[ui::test]
fn the_row_replaced_closes_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    rest_on(&view, cx, Some(0), 0);
    assert!(tip(&view, cx).is_some());
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.click(grid_interact::Cell { row: 0, column: 0 }, false, false, cx);
            state.delete_rows(cx);
        })
    });
    settle(cx);
    assert_eq!(tip(&view, cx), None, "never another row's text");
}

#[ui::test]
fn a_host_turns_tips_off_or_gives_its_own(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    view.update(cx, |view, cx| {
        view.set_tooltip_rule(
            |row, column| match (row, column.as_str()) {
                (None, "name") => CellTip::Text("Who it is".into()),
                (Some(RowId(1)), _) => CellTip::Off,
                _ => CellTip::Auto,
            },
            cx,
        )
    });
    rest_on(&view, cx, None, 0);
    assert_eq!(tip(&view, cx).as_deref(), Some("Who it is"));
    rest_on(&view, cx, Some(0), 0);
    assert_eq!(tip(&view, cx), None, "row 1 has tips off");
    rest_on(&view, cx, Some(2), 0);
    assert!(tip(&view, cx).is_some());
}
