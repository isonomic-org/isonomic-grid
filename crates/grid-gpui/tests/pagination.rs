// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pages of rows in a headless window: the page controls, the page
//! info, keys past a page's end, and a new sort going back to page 1.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{active, keys, open, settle, text};
use grid_core::{ColumnId, Condition, Direction, MIN_PAGE_SIZE, Value};
use grid_gpui::{GridEvent, GridState, GridView};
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

fn info(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Option<String> {
    with(view, cx, |state, _| state.page_info())
}

#[ui::test]
fn next_moves_from_the_first_hundred_rows_to_the_second(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 250);
    let said = notices(&view, cx);
    with(&view, cx, |state, cx| state.set_pagination(Some(100), cx));
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 100);
    assert_eq!(info(&view, cx).as_deref(), Some("Rows 1 to 100 of 250"));
    assert!(!with(&view, cx, |state, _| state.has_previous_page()), "page 1 has no previous");
    with(&view, cx, |state, cx| state.next_page(cx));
    assert_eq!(info(&view, cx).as_deref(), Some("Rows 101 to 200 of 250"));
    assert_eq!(text(&view, cx, 0, 0), "row 000100");
    assert_eq!(said.borrow().last().map(String::as_str), Some("Rows 101 to 200 of 250"));
    // The last page is shorter, and has no next.
    with(&view, cx, |state, cx| state.last_page(cx));
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 50);
    assert!(!with(&view, cx, |state, _| state.has_next_page()));
    assert_eq!(with(&view, cx, |state, _| state.page_count()), Some(3));
    with(&view, cx, |state, cx| state.set_pagination(None, cx));
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 250);
    assert_eq!(info(&view, cx), None);
}

#[ui::test]
fn arrow_down_from_the_last_row_of_a_page_lands_on_the_next(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 25);
    with(&view, cx, |state, cx| state.set_pagination(Some(10), cx));
    for _ in 0..9 {
        keys(cx, "down");
    }
    let at = active(&view, cx).row;
    assert_eq!(at, 9, "on the last row of page 1");
    keys(cx, "down");
    assert_eq!(active(&view, cx).row, 0);
    assert_eq!(text(&view, cx, 0, 0), "row 000010");
    keys(cx, "up");
    assert_eq!(active(&view, cx).row, 9);
    assert_eq!(text(&view, cx, 9, 0), "row 000009");
}

#[ui::test]
fn sorting_and_filtering_go_back_to_page_one(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 250);
    with(&view, cx, |state, cx| {
        state.set_pagination(Some(100), cx);
        state.go_to_page(2, cx);
    });
    assert_eq!(with(&view, cx, |state, _| state.pages().map(|p| p.page)), Some(2));
    with(&view, cx, |state, cx| state.sort(2, Some(Direction::Ascending), cx));
    assert_eq!(with(&view, cx, |state, _| state.pages().map(|p| p.page)), Some(0));
    with(&view, cx, |state, cx| state.go_to_page(2, cx));
    let team = ColumnId::new("team");
    let core = Condition::Equals(Value::text("core"));
    with(&view, cx, |state, cx| assert!(state.set_column_filter(&team, Some(core), cx)));
    assert_eq!(info(&view, cx).as_deref(), Some("Rows 1 to 84 of 84"));
}

#[ui::test]
fn a_page_size_of_zero_is_raised_and_a_large_one_is_one_page(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30);
    with(&view, cx, |state, cx| state.set_pagination(Some(0), cx));
    assert_eq!(with(&view, cx, |state, _| state.pages().map(|p| p.size)), Some(MIN_PAGE_SIZE));
    with(&view, cx, |state, cx| state.set_page_size(1_000, cx));
    assert_eq!(info(&view, cx).as_deref(), Some("Rows 1 to 30 of 30"));
    assert!(!with(&view, cx, |state, _| state.has_next_page()));
    assert!(!with(&view, cx, |state, _| state.has_previous_page()));
}

#[ui::test]
fn the_page_and_its_size_are_saved_with_the_view(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 250);
    with(&view, cx, |state, cx| {
        state.set_pagination(Some(50), cx);
        state.go_to_page(3, cx);
    });
    let saved = with(&view, cx, |state, _| state.view_state());
    assert_eq!(saved.pages.map(|pages| (pages.size, pages.page)), Some((50, 3)));
    // Through text and back, then shown on a grid that scrolls.
    let json = serde_json::to_string(&saved).unwrap();
    let read: grid_core::GridViewState = serde_json::from_str(&json).unwrap();
    let (other, cx) = open(cx, 250);
    let skipped = with(&other, cx, |state, cx| state.set_view_state(&read, cx));
    assert!(skipped.is_empty(), "{skipped:?}");
    assert_eq!(info(&other, cx).as_deref(), Some("Rows 151 to 200 of 250"));
    assert_eq!(text(&other, cx, 0, 0), "row 000150");
    // A view saved scrolling scrolls.
    let scrolling = grid_core::GridViewState::default();
    assert!(!serde_json::to_string(&scrolling).unwrap().contains("pages"), "nothing saved");
    with(&other, cx, |state, cx| state.set_view_state(&scrolling, cx));
    assert_eq!(info(&other, cx), None);
    assert_eq!(with(&other, cx, |state, _| state.row_count()), 250);
}

#[ui::test]
fn a_saved_page_of_size_zero_or_past_the_end_is_held_to_what_there_is(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30);
    let saved: grid_core::GridViewState =
        serde_json::from_str(r#"{ "pages": { "size": 0, "page": 900 } }"#).unwrap();
    with(&view, cx, |state, cx| state.set_view_state(&saved, cx));
    assert_eq!(with(&view, cx, |state, _| state.pages().map(|p| p.size)), Some(MIN_PAGE_SIZE));
    assert_eq!(info(&view, cx).as_deref(), Some("Rows 30 to 30 of 30"));
}
