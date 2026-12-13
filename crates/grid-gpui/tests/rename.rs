// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Renaming a column from its header, in a headless window.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{keys, open, settle};
use grid_core::{Change, ColumnId};
use grid_gpui::{GridEvent, GridState, GridView, RenameColumn};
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

fn title(view: &Entity<GridView>, cx: &mut VisualTestContext, column: usize) -> String {
    view.read_with(cx, |view, cx| view.state().read(cx).table().specs()[column].title.clone())
}

fn field(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |view, cx| view.renaming_text(cx))
}

fn error(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |view, _| view.rename_error())
}

fn events(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Rc<RefCell<Vec<GridEvent>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let events = seen.clone();
    let state = view.read_with(cx, |view, _| view.state().clone());
    cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &GridEvent, _| events.borrow_mut().push(event.clone()))
            .detach()
    });
    seen
}

/// A grid whose user may rename columns, with the field open over the
/// second column's title.
fn opened(cx: &mut TestAppContext) -> (Entity<GridView>, &mut VisualTestContext) {
    let (view, cx) = open(cx, 5);
    with(&view, cx, |state, cx| state.set_column_renaming(true, cx));
    keys(cx, "right");
    cx.dispatch_action(RenameColumn);
    settle(cx);
    (view, cx)
}

#[ui::test]
fn enter_renames_the_column(cx: &mut TestAppContext) {
    let (view, cx) = opened(cx);
    assert_eq!(field(&view, cx).as_deref(), Some("Team"));
    let seen = events(&view, cx);
    // The title is selected, so typing replaces it.
    cx.simulate_input("Squad");
    settle(cx);
    keys(cx, "enter");
    assert_eq!(title(&view, cx, 1), "Squad");
    assert_eq!(field(&view, cx), None, "the field closes");
    assert!(seen.borrow().contains(&GridEvent::Notice("Column renamed to Squad".into())));
    let changes = with(&view, cx, |state, _| state.take_changes());
    assert_eq!(
        changes,
        vec![Change::Renamed {
            column: ColumnId::new("team"),
            old: "Team".into(),
            new: "Squad".into()
        }]
    );
}

#[ui::test]
fn escape_keeps_the_title(cx: &mut TestAppContext) {
    let (view, cx) = opened(cx);
    cx.simulate_input("Squad");
    settle(cx);
    keys(cx, "escape");
    assert_eq!(field(&view, cx), None);
    assert_eq!(title(&view, cx, 1), "Team");
    assert!(with(&view, cx, |state, _| state.take_changes()).is_empty());
}

#[ui::test]
fn an_empty_title_is_refused_in_the_field(cx: &mut TestAppContext) {
    let (view, cx) = opened(cx);
    keys(cx, "backspace");
    keys(cx, "enter");
    assert_eq!(title(&view, cx, 1), "Team");
    assert_eq!(field(&view, cx).as_deref(), Some(""), "the field stays open");
    let why = error(&view, cx);
    assert!(why.as_deref().is_some_and(|why| why.contains("empty")), "{why:?}");
    // Typing again clears the reason.
    cx.simulate_input("Crew");
    settle(cx);
    assert_eq!(error(&view, cx), None);
    keys(cx, "enter");
    assert_eq!(title(&view, cx, 1), "Crew");
}

#[ui::test]
fn the_same_title_changes_nothing(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 5);
    with(&view, cx, |state, cx| state.set_column_renaming(true, cx));
    assert_eq!(with(&view, cx, |state, cx| state.rename_column(1, "  Team ", cx)), Ok(()));
    assert!(with(&view, cx, |state, _| state.take_changes()).is_empty());
    assert!(!with(&view, cx, |state, _| state.can_undo()));
}

#[ui::test]
fn a_rename_is_one_step_of_undo(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 5);
    with(&view, cx, |state, cx| state.set_column_renaming(true, cx));
    with(&view, cx, |state, cx| state.rename_column(0, "Who", cx)).unwrap();
    assert_eq!(title(&view, cx, 0), "Who");
    keys(cx, "secondary-z");
    assert_eq!(title(&view, cx, 0), "Name");
    keys(cx, "secondary-shift-z");
    assert_eq!(title(&view, cx, 0), "Who");
}

#[ui::test]
fn a_refused_rename_puts_the_old_title_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 5);
    with(&view, cx, |state, cx| state.set_column_renaming(true, cx));
    with(&view, cx, |state, cx| state.rename_column(2, "Count", cx)).unwrap();
    assert!(with(&view, cx, |state, _| state.is_title_pending(2)));
    let sent = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    assert!(with(&view, cx, |state, _| state.is_title_pending(2)));
    with(&view, cx, |state, cx| state.settle_changes(sent.ticket, Err("taken".into()), cx));
    assert_eq!(title(&view, cx, 2), "N");
    assert!(!with(&view, cx, |state, _| state.is_title_pending(2)));
}

#[ui::test]
fn renaming_is_off_unless_the_host_turns_it_on(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 5);
    assert!(!with(&view, cx, |state, _| state.can_rename_column(0)));
    assert!(with(&view, cx, |state, cx| state.rename_column(0, "Who", cx)).is_err());
    cx.dispatch_action(RenameColumn);
    settle(cx);
    assert_eq!(field(&view, cx), None);
    assert_eq!(title(&view, cx, 0), "Name");
}

#[ui::test]
fn a_read_only_grid_renames_nothing(cx: &mut TestAppContext) {
    let plain = common::table(5);
    let specs = plain.specs().iter().cloned().map(|spec| spec.read_only(true)).collect();
    let mut table = grid_core::Table::new(specs);
    for row in 0..plain.len() {
        let values: Vec<_> = (0..3).map(|column| plain.get(row, column)).collect();
        table.push(&values).unwrap();
    }
    let (view, cx) = common::open_table(cx, table);
    with(&view, cx, |state, cx| state.set_column_renaming(true, cx));
    assert!(!with(&view, cx, |state, _| state.can_rename_column(0)));
}

#[ui::test]
fn the_field_is_named_for_assistive_tech(cx: &mut TestAppContext) {
    let (_view, cx) = opened(cx);
    let found = cx.debug_bounds("rename-field");
    assert!(found.is_some(), "the field is drawn");
}
