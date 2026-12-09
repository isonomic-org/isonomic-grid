// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pastes on read-only tables and columns, in headless windows: a
//! read-only table takes no paste, nor the rows one would add; a new
//! row gives no value to a read-only column.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{click, open_table, settle, table, text};
use grid_core::{Table, Value};
use grid_gpui::{GridEvent, GridState, GridView};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

const WHY: &str = "the table is read-only";

/// The common table with the columns `read_only` names read-only.
fn locking(rows: usize, read_only: &[&str]) -> Table {
    let plain = table(rows);
    let specs = (plain.specs().iter().cloned())
        .map(|spec| {
            let locked = read_only.contains(&spec.id.as_str());
            spec.read_only(locked)
        })
        .collect();
    let mut out = Table::new(specs);
    for row in 0..plain.len() {
        let values: Vec<Value> = (0..3).map(|column| plain.get(row, column)).collect();
        out.push(&values).unwrap();
    }
    out
}

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    settle(cx);
    out
}

fn refusals(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Rc<RefCell<Vec<String>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let events = seen.clone();
    let state = view.read_with(cx, |view, _| view.state().clone());
    cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &GridEvent, _| {
            if let GridEvent::Refused(why) = event {
                events.borrow_mut().push(why.clone());
            }
        })
        .detach()
    });
    seen
}

#[ui::test]
fn a_paste_past_the_last_row_of_a_read_only_table_adds_no_rows(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, locking(2, &["name", "team", "n"]));
    let refused = refusals(&view, cx);
    click(&view, cx, 1, 0, Modifiers::none());
    with(&view, cx, |state, cx| state.paste_text("a\t1\nb\t2\nc\t3\nd\t4", cx));
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 2);
    assert!(with(&view, cx, |state, _| state.take_changes()).is_empty());
    assert_eq!(*refused.borrow(), [WHY]);
    assert_eq!(text(&view, cx, 1, 0), "row 000001");
}

#[ui::test]
fn a_new_row_from_a_paste_gives_no_value_to_a_read_only_column(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, locking(2, &["n"]));
    let refused = refusals(&view, cx);
    // Into "team" and "n": "n" is passed over, on the row there and on
    // the row the paste adds.
    click(&view, cx, 1, 1, Modifiers::none());
    with(&view, cx, |state, cx| state.paste_text("x\t7\ny\t8", cx));
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 3);
    assert_eq!((text(&view, cx, 1, 1), text(&view, cx, 1, 2)), ("x".into(), "1".into()));
    assert_eq!((text(&view, cx, 2, 1), text(&view, cx, 2, 2)), ("y".into(), String::new()));
    assert!(refused.borrow().is_empty(), "{:?}", refused.borrow());
}
