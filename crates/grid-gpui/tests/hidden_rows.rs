// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Hidden and trimmed rows, in a headless window: out of view and of
//! navigation, search and copy, kept in the data, and shown again.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{active, keys, open, settle, text};
use grid_core::{Edit, RowId};
use grid_gpui::{Empty, GridEvent, GridState, GridView, HideRows, ShowHiddenRows};
use ui::{Entity, TestAppContext, VisualTestContext};

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    settle(cx);
    out
}

fn notices(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Rc<RefCell<Vec<String>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let events = seen.clone();
    let state = view.read_with(cx, |view, _| view.state().clone());
    cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &GridEvent, _| {
            if let GridEvent::Notice(text) = event {
                events.borrow_mut().push(text.clone());
            }
        })
        .detach()
    });
    seen
}

fn rows(view: &Entity<GridView>, cx: &mut VisualTestContext) -> usize {
    with(view, cx, |state, _| state.row_count())
}

#[ui::test]
fn hiding_the_active_row_moves_to_the_next_and_show_all_restores(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 5);
    let said = notices(&view, cx);
    keys(cx, "down");
    cx.dispatch_action(HideRows);
    settle(cx);
    assert_eq!(said.borrow().as_slice(), ["1 row hidden"]);
    assert_eq!(rows(&view, cx), 4);
    assert_eq!(active(&view, cx).row, 1);
    assert_eq!(text(&view, cx, 1, 0), "row 000002", "the active cell is on the next row");
    assert_eq!(with(&view, cx, |state, _| state.table().len()), 5, "the row stays in the data");
    assert_eq!(with(&view, cx, |state, _| state.hidden_notice()), Some("1 row hidden".into()));
    // Search and copy pass over it.
    with(&view, cx, |state, cx| state.set_search("000001", cx));
    assert_eq!(rows(&view, cx), 0);
    with(&view, cx, |state, cx| state.set_search("", cx));
    keys(cx, "up");
    let at = active(&view, cx).row;
    assert_eq!(text(&view, cx, at, 0), "row 000000");
    cx.dispatch_action(ShowHiddenRows);
    settle(cx);
    assert_eq!(rows(&view, cx), 5);
    assert_eq!(with(&view, cx, |state, _| state.hidden_notice()), None);
    assert_eq!(said.borrow().last().map(String::as_str), Some("1 row shown"));
}

#[ui::test]
fn hiding_every_row_shows_the_empty_state_with_show_all(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 4);
    with(&view, cx, |state, cx| state.hide_all_rows(cx));
    assert_eq!(rows(&view, cx), 0);
    assert_eq!(with(&view, cx, |state, _| state.empty()), Some(Empty::AllHidden));
    let message = view.update(cx, |view, cx| view.empty_message(cx));
    assert_eq!(message.as_deref(), Some("Every row is hidden"));
    with(&view, cx, |state, cx| state.show_hidden_rows(cx));
    assert_eq!(rows(&view, cx), 4);
}

#[ui::test]
fn hidden_rows_with_filters_and_a_deleted_hidden_row(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    with(&view, cx, |state, cx| state.hide_rows(&[RowId(1), RowId(2)], cx));
    with(&view, cx, |state, cx| state.set_search("core", cx));
    // Teams run core, apps, infra: rows 1 and 4 are core; 1 is hidden.
    assert_eq!(rows(&view, cx), 1);
    with(&view, cx, |state, cx| state.set_search("", cx));
    with(&view, cx, |state, cx| state.receive(&[Edit::DeleteRow { row: RowId(1) }], 0, cx));
    assert_eq!(with(&view, cx, |state, _| state.hidden_count()), 1, "the deleted row left the set");
    assert_eq!(rows(&view, cx), 4);
}

#[ui::test]
fn trimmed_rows_stay_out_when_hidden_ones_are_shown(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 5);
    with(&view, cx, |state, cx| {
        state.set_trimmed_rows(&[RowId(5)], cx);
        state.hide_rows(&[RowId(1)], cx);
    });
    assert_eq!(rows(&view, cx), 3);
    with(&view, cx, |state, cx| state.show_hidden_rows(cx));
    assert_eq!(rows(&view, cx), 4);
    assert!(with(&view, cx, |state, _| state.is_row_trimmed(RowId(5))));
}

#[ui::test]
fn a_million_hidden_rows_are_kept_as_the_rows_shown(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 1_000);
    let all: Vec<RowId> = (1..=1_000).map(RowId).collect();
    with(&view, cx, |state, cx| state.hide_rows(&all[..990], cx));
    assert_eq!(rows(&view, cx), 10);
    assert_eq!(with(&view, cx, |state, _| state.hidden_count()), 990);
    assert_eq!(with(&view, cx, |state, _| state.hidden_stored()), 10, "stored as all-except");
}
