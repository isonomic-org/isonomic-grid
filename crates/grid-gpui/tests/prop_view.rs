// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Property: undo restores, through the real view. Random sequences of
//! what a person does to a grid in a headless window (moving, ranges
//! by keys, clicks, typing into cells, refused text, clearing, copy,
//! cut and paste, fills, rows added, deleted and moved, sorting from a
//! title), undone with the keys until there is nothing left to undo,
//! give back the table the grid opened with, row IDs and order
//! included; redone as many steps with the keys, the table the
//! sequence reached.
//!
//! Seeded: `GRID_PROP_SEED`, `GRID_PROP_CASES` and `GRID_PROP_BASE` as
//! `qa/props/harness.rs` says.

extern crate ui as gpui;

mod common;
#[path = "../../../qa/props/harness.rs"]
mod harness;

use common::{click, keys, open_table, settle};
use grid_core::{ColumnSpec, ColumnType, Table, Value};
use grid_gpui::GridView;
use harness::{Rng, check};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

fn table(rng: &mut Rng) -> Table {
    let specs = vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
        ColumnSpec::new("done", "Done", ColumnType::Bool),
    ];
    let mut table = Table::new(specs);
    for at in 0..1 + rng.below(12) {
        let name = if rng.one_in(5) { Value::Null } else { Value::text(&format!("r{at}")) };
        let n = if rng.one_in(5) { Value::Null } else { Value::Int(rng.range(-50, 50)) };
        table.push(&[name, n, Value::Bool(rng.coin())]).unwrap();
    }
    table
}

/// The table as text, with each row's ID, in the table's order.
fn snapshot(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |view, cx| {
        let table = view.state().read(cx).table();
        (0..table.len())
            .map(|row| format!("{:?} {:?}", table.row_id(row), table.row(row)))
            .collect()
    })
}

fn rows_shown(view: &Entity<GridView>, cx: &mut VisualTestContext) -> usize {
    view.read_with(cx, |view, cx| view.state().read(cx).table().len())
}

fn can(view: &Entity<GridView>, cx: &mut VisualTestContext, redo: bool) -> bool {
    view.read_with(cx, |view, cx| {
        let state = view.state().read(cx);
        if redo { state.can_redo() } else { state.can_undo() }
    })
}

/// One thing a person does; returns what it was, for the failure.
fn act(rng: &mut Rng, view: &Entity<GridView>, cx: &mut VisualTestContext) -> String {
    let moves = ["up", "down", "left", "right", "home", "end", "tab", "shift-tab"];
    let ranges = ["shift-up", "shift-down", "shift-left", "shift-right", "shift-space"];
    let edits = [
        "delete",
        "secondary-enter",
        "secondary-shift-enter",
        "secondary-backspace",
        "secondary-alt-up",
        "secondary-alt-down",
        "secondary-d",
        "secondary-r",
        "secondary-c",
        "secondary-x",
        "secondary-v",
        "secondary-z",
        "secondary-shift-z",
    ];
    match rng.below(10) {
        0 | 1 => {
            let key = *rng.pick(&moves);
            keys(cx, key);
            key.to_owned()
        }
        2 => {
            let key = *rng.pick(&ranges);
            keys(cx, key);
            key.to_owned()
        }
        3 | 4 => {
            let key = *rng.pick(&edits);
            keys(cx, key);
            key.to_owned()
        }
        5 | 6 => {
            // Text into the active cell: a number, a word or nothing.
            let typed = match rng.below(3) {
                0 => rng.range(-999, 999).to_string(),
                1 => format!("w{}", rng.below(9)),
                _ => String::new(),
            };
            keys(cx, "f2");
            cx.simulate_input(&typed);
            settle(cx);
            let end = *rng.pick(&["enter", "tab", "escape", "up"]);
            keys(cx, end);
            // A refused value keeps the editor open: let it go.
            keys(cx, "escape");
            format!("type {typed:?} then {end}")
        }
        7 => {
            let rows = rows_shown(view, cx);
            if rows == 0 {
                return "nothing to click".to_owned();
            }
            let (row, column) = (rng.below(rows.min(8)), rng.below(3));
            let shift = if rng.one_in(3) { Modifiers::shift() } else { Modifiers::none() };
            click(view, cx, row, column, shift);
            format!("click {row},{column}")
        }
        8 => {
            // A press on a yes-or-no cell flips it.
            keys(cx, "space");
            "space".to_owned()
        }
        _ => {
            let point = view.read_with(cx, |view, _| view.header_point(rng.below(3)));
            match point {
                Some(point) => {
                    cx.simulate_click(point, Modifiers::none());
                    settle(cx);
                    "title click".to_owned()
                }
                None => "no title".to_owned(),
            }
        }
    }
}

#[ui::test]
fn undo_restores_through_the_view(cx: &mut TestAppContext) {
    check("view_undo_restores", 40, |rng| {
        let (view, cx) = open_table(cx, table(rng));
        let start = snapshot(&view, cx);
        let mut done = Vec::new();
        for _ in 0..1 + rng.below(25) {
            done.push(act(rng, &view, cx));
        }
        keys(cx, "escape");
        let end = snapshot(&view, cx);
        let mut undone = 0;
        while can(&view, cx, false) && undone < 400 {
            keys(cx, "secondary-z");
            undone += 1;
        }
        assert!(!can(&view, cx, false), "undo runs out after {done:?}");
        assert_eq!(snapshot(&view, cx), start, "undo to the start restores, after {done:?}");
        // As many steps forward as back: steps the sequence itself
        // undid and left to redo stay undone.
        for _ in 0..undone {
            assert!(can(&view, cx, true), "each step undone redoes, after {done:?}");
            keys(cx, "secondary-shift-z");
        }
        assert_eq!(snapshot(&view, cx), end, "redo to the end replays, after {done:?}");
        // Each case opens a window: close it, so many cases stay cheap.
        cx.update(|window, _| window.remove_window());
    });
}
