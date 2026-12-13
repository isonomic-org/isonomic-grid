// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Adding, retyping and deleting columns through the source, in a
//! headless window: the view follows by column ID, and undo puts back.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{active, keys, open, settle};
use grid_core::{ColumnId, ColumnType, Condition, Direction, RetypePreview, Value};
use grid_gpui::{DeleteColumn, GridEvent, GridState, GridView, InsertColumn};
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

fn shown(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<String> {
    with(view, cx, |state, _| {
        state.shown_columns().iter().map(|id| id.as_str().to_owned()).collect()
    })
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

fn notices(seen: &Rc<RefCell<Vec<GridEvent>>>) -> Vec<String> {
    let notice = |event: &GridEvent| match event {
        GridEvent::Notice(text) => Some(text.clone()),
        _ => None,
    };
    seen.borrow().iter().filter_map(notice).collect()
}

#[ui::test]
fn the_menu_inserts_a_column_after_the_current_one(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 5);
    cx.dispatch_action(InsertColumn);
    settle(cx);
    assert_eq!(shown(&view, cx), ["name", "team", "n"], "off by default");
    with(&view, cx, |state, cx| state.set_column_editing(true, cx));
    assert!(with(&view, cx, |state, _| state.can_edit_columns()));
    let seen = events(&view, cx);
    cx.dispatch_action(InsertColumn);
    settle(cx);
    assert_eq!(shown(&view, cx), ["name", "Column 4", "team", "n"]);
    assert_eq!(active(&view, cx).column, 1, "the new column's cell is active");
    assert_eq!(notices(&seen), ["Column Column 4 added"]);
    with(&view, cx, |state, cx| state.undo(cx));
    assert_eq!(shown(&view, cx), ["name", "team", "n"]);
}

#[ui::test]
fn deleting_the_active_column_drops_its_sort_and_filter_and_undo_restores(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    with(&view, cx, |state, cx| {
        state.set_column_editing(true, cx);
        state.set_width(1, 20.0, cx);
        state.sort(1, Some(Direction::Ascending), cx);
        let team = ColumnId::new("team");
        assert!(state.set_column_filter(&team, Some(Condition::Contains("o".into())), cx));
    });
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 2);
    keys(cx, "right");
    let seen = events(&view, cx);
    cx.dispatch_action(DeleteColumn);
    settle(cx);
    assert_eq!(shown(&view, cx), ["name", "n"]);
    with(&view, cx, |state, _| {
        assert!(state.query().sort.is_empty(), "the sort on the deleted column went");
        assert!(state.query().filter.is_none(), "and its filter");
        assert_eq!(state.row_count(), 6);
        assert_eq!(state.widths().len(), 2);
    });
    assert!(active(&view, cx).column < 2, "the active cell stays on a shown column");
    let said = notices(&seen);
    assert!(
        said.iter().any(|n| n.contains("Team deleted; its width, sort and filters")),
        "{said:?}"
    );
    with(&view, cx, |state, cx| state.undo(cx));
    assert_eq!(shown(&view, cx), ["name", "team", "n"]);
    let team = with(&view, cx, |state, _| state.table().get(0, 1));
    assert_eq!(team, Value::text("core"), "its values are back");
}

#[ui::test]
fn retyping_previews_the_loss_and_undo_restores(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    with(&view, cx, |state, cx| state.set_column_editing(true, cx));
    let preview = with(&view, cx, |state, _| state.retype_preview(0, ColumnType::Int));
    assert_eq!(preview, Ok(RetypePreview::new(0, 3, 0)));
    let preview = with(&view, cx, |state, _| state.retype_preview(2, ColumnType::Text));
    assert_eq!(preview, Ok(RetypePreview::new(3, 0, 0)));
    let seen = events(&view, cx);
    let done = with(&view, cx, |state, cx| state.retype_column(0, ColumnType::Int, cx));
    assert_eq!(done, Ok(RetypePreview::new(0, 3, 0)));
    assert_eq!(notices(&seen), ["Column Name retyped; 3 values were lost"]);
    with(&view, cx, |state, cx| {
        assert_eq!(state.table().specs()[0].ty, ColumnType::Int);
        assert_eq!(state.cell_text(0, 0), "");
        state.undo(cx);
    });
    with(&view, cx, |state, _| {
        assert_eq!(state.table().specs()[0].ty, ColumnType::Text);
        assert_eq!(state.cell_text(0, 0), "row 000000");
    });
}

#[ui::test]
fn a_read_only_grid_or_the_last_column_refuses(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 2);
    let refused = with(&view, cx, |state, cx| state.delete_column(0, cx));
    assert!(refused.is_err(), "column editing is off");
    with(&view, cx, |state, cx| {
        state.set_column_editing(true, cx);
        state.delete_column(0, cx).unwrap();
        state.delete_column(0, cx).unwrap();
        assert!(state.delete_column(0, cx).is_err(), "a table keeps one column");
    });
    assert_eq!(shown(&view, cx), ["n"]);
}
