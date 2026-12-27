// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The page buttons in the status bar, pressed with the pointer in a
//! headless window: first, previous, next and last, and which of them
//! are disabled at either end.

extern crate ui as gpui;

mod common;

use common::{open, settle, text};
use grid_gpui::GridView;
use ui::test::TestQueryExt as _;
use ui::{Entity, Modifiers, Role, TestAppContext, VisualTestContext};

fn info(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Option<String> {
    view.update(cx, |view, cx| view.state().update(cx, |state, _| state.page_info()))
}

/// Where the button with this label is drawn, and whether it is off.
fn button(cx: &mut VisualTestContext, label: &str) -> (ui::Point<ui::Pixels>, bool) {
    cx.update(|window, _| {
        let buttons = window.find_all_by_role(Role::Button);
        let found = buttons.iter().find(|button| button.label() == Some(label));
        let found = found.unwrap_or_else(|| panic!("a button named {label}"));
        (found.bounds().center(), found.disabled().unwrap_or(false))
    })
}

fn press(cx: &mut VisualTestContext, label: &str) {
    let (at, _) = button(cx, label);
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
    settle(cx);
}

#[ui::test]
fn the_page_buttons_move_between_pages_and_switch_off_at_the_ends(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 250);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.set_pagination(Some(100), cx))
    });
    settle(cx);
    assert_eq!(info(&view, cx).as_deref(), Some("Rows 1 to 100 of 250"));
    assert!(button(cx, "First page").1 && button(cx, "Previous page").1, "no way back on page 1");
    assert!(!button(cx, "Next page").1 && !button(cx, "Last page").1);

    press(cx, "Next page");
    assert_eq!(info(&view, cx).as_deref(), Some("Rows 101 to 200 of 250"));
    assert_eq!(text(&view, cx, 0, 0), "row 000100");
    assert!(!button(cx, "First page").1 && !button(cx, "Previous page").1);

    press(cx, "Last page");
    assert_eq!(info(&view, cx).as_deref(), Some("Rows 201 to 250 of 250"));
    assert!(button(cx, "Next page").1 && button(cx, "Last page").1, "no way on from the last");

    press(cx, "Previous page");
    assert_eq!(info(&view, cx).as_deref(), Some("Rows 101 to 200 of 250"));
    press(cx, "First page");
    assert_eq!(info(&view, cx).as_deref(), Some("Rows 1 to 100 of 250"));
    assert_eq!(text(&view, cx, 0, 0), "row 000000");
}

/// Presses the entry with this label in the menu that is open.
fn press_entry(cx: &mut VisualTestContext, label: &str) {
    common::next_frames(cx);
    let entry = cx.update(|window, _| {
        let items = window.find_all_by_role(Role::MenuItem);
        let found = items.iter().find(|item| item.label() == Some(label));
        found.map(|item| item.bounds().center())
    });
    let at = entry.unwrap_or_else(|| panic!("the menu has {label}"));
    cx.simulate_click(at, Modifiers::none());
    settle(cx);
}

#[ui::test]
fn the_page_size_select_changes_how_many_rows_a_page_holds(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 250);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.set_pagination(Some(100), cx))
    });
    settle(cx);
    let size = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        view.update(cx, |view, cx| view.state().read(cx).pages().map(|pages| pages.size))
    };
    assert!(!button(cx, "Rows per page").1, "the select is on");
    press(cx, "Rows per page");
    press_entry(cx, "50 a page");
    assert_eq!(size(&view, cx), Some(50));
    assert_eq!(info(&view, cx).as_deref(), Some("Rows 1 to 50 of 250"));
    // A larger size than the rows: one page, the buttons off.
    press(cx, "Rows per page");
    press_entry(cx, "1,000 a page");
    assert_eq!(info(&view, cx).as_deref(), Some("Rows 1 to 250 of 250"));
    assert!(button(cx, "Next page").1 && button(cx, "Previous page").1);
}
