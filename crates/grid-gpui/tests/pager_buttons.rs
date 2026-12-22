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
