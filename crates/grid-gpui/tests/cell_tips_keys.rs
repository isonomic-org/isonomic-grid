// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cell tooltips by default, on group rows, and from the keyboard:
//! a cut cell shows its text with nothing turned on, a group row's
//! cut label shows its key and count, and `DescribeCell` shows the
//! active cell's whole text at once.

extern crate ui as gpui;

mod common;

use std::time::Duration;

use common::{keys, open_table, settle};
use grid_core::{ColumnId, ColumnSpec, ColumnType, Expansion, Table, Value, ViewQuery};
use grid_gpui::{CellTip, DescribeCell, GridView};
use ui::{Entity, Focusable as _, Modifiers, TestAppContext, VisualTestContext};

const KEY: &str = "a team with a name much too long for its narrow column";

fn table() -> Table {
    let specs = vec![
        ColumnSpec::new("team", "Team", ColumnType::Text),
        ColumnSpec::new("name", "Name", ColumnType::Text),
    ];
    let mut table = Table::new(specs);
    let long = "word ".repeat(40);
    for (team, name) in [(KEY, long.as_str()), (KEY, "abc"), ("b", "")] {
        table.push(&[Value::text(team), Value::text(name)]).unwrap();
    }
    table
}

fn open(cx: &mut TestAppContext) -> (Entity<GridView>, &mut VisualTestContext) {
    let (view, cx) = open_table(cx, table());
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.set_width(0, 8.0, cx);
            state.set_width(1, 6.0, cx);
        })
    });
    settle(cx);
    (view, cx)
}

fn rest_on(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize, column: usize) {
    let at = view.read_with(cx, |view, _| view.cell_bounds(row, column)).unwrap().center();
    cx.simulate_mouse_move(at, None, Modifiers::default());
    cx.executor().advance_clock(Duration::from_secs(2));
    settle(cx);
}

fn tip(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |view, _| view.tooltip_text())
}

fn describe(view: &Entity<GridView>, cx: &mut VisualTestContext) {
    cx.update(|window, cx| {
        let focus = view.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        window.dispatch_action(Box::new(DescribeCell), cx);
    });
    settle(cx);
}

#[ui::test]
fn a_cut_cell_shows_its_text_with_nothing_turned_on(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    rest_on(&view, cx, 0, 1);
    let text = tip(&view, cx).expect("on by default");
    assert_eq!(text.trim_end(), "word ".repeat(40).trim_end());
}

#[ui::test]
fn a_group_rows_cut_label_shows_its_key_and_count(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let group_by = vec![ColumnId::new("team")];
            let query = ViewQuery { group_by, expanded: Expansion::All, ..Default::default() };
            state.set_query(query, cx);
        })
    });
    settle(cx);
    let group = view.update(cx, |view, cx| {
        view.state().update(cx, |state, _| {
            (0..state.row_count())
                .find(|row| state.is_group(*row) && state.cell_text(*row, 0).contains(KEY))
        })
    });
    let group = group.expect("the long key's group");
    rest_on(&view, cx, group, 0);
    assert_eq!(tip(&view, cx), Some(format!("{KEY} (2)")));
}

#[ui::test]
fn describe_cell_shows_the_active_cells_whole_text_at_once(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    // A cut cell, from the keyboard, with no wait.
    keys(cx, "right");
    describe(&view, cx);
    assert_eq!(
        tip(&view, cx).map(|text| text.trim_end().to_owned()),
        Some("word ".repeat(40).trim_end().to_owned())
    );
    // A key puts it away; a cell that fits still shows its text.
    keys(cx, "down");
    let active = view.read_with(cx, |view, cx| view.state().read(cx).selection().active);
    assert_eq!((active.row, active.column), (1, 1), "the key moved down");
    assert_eq!(tip(&view, cx), None);
    describe(&view, cx);
    assert_eq!(tip(&view, cx), Some("abc".to_owned()));
    // An empty cell shows none.
    keys(cx, "down");
    describe(&view, cx);
    assert_eq!(tip(&view, cx), None);
    // With cell tooltips off it still answers the keyboard.
    view.update(cx, |view, cx| view.set_cell_tooltips(false, cx));
    keys(cx, "up");
    describe(&view, cx);
    assert_eq!(tip(&view, cx), Some("abc".to_owned()));
}

#[ui::test]
fn describe_cell_follows_the_hosts_rule(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    view.update(cx, |view, cx| {
        view.set_tooltip_rule(
            |row, column| match (row, column.as_str()) {
                (Some(_), "team") => CellTip::Text("their own".to_owned()),
                (Some(_), "name") => CellTip::Off,
                _ => CellTip::Auto,
            },
            cx,
        )
    });
    describe(&view, cx);
    assert_eq!(tip(&view, cx), Some("their own".to_owned()));
    keys(cx, "right");
    describe(&view, cx);
    assert_eq!(tip(&view, cx), None, "the rule turns it off");
}
