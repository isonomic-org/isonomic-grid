// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The buttons of the status bar, the find bar and the filter builder,
//! pressed with the pointer in a headless window.

extern crate ui as gpui;

mod common;

use common::{keys, open, settle};
use grid_core::{ColumnFilter, ColumnId, Condition, FilterTree, Value};
use grid_gpui::{GridState, GridView};
use ui::test::TestQueryExt as _;
use ui::{Entity, Modifiers, Role, TestAppContext, VisualTestContext};

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    view.update(cx, |view, cx| view.state().update(cx, f))
}

fn click_at(cx: &mut VisualTestContext, at: ui::Point<ui::Pixels>) {
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
    settle(cx);
}

/// Presses the button labelled so, by its name to assistive technology.
fn press_named(cx: &mut VisualTestContext, label: &str) {
    let at = cx.update(|window, _| {
        let buttons = window.find_all_by_role(Role::Button);
        let found = buttons.iter().find(|button| button.label() == Some(label));
        found.map(|button| button.bounds().center())
    });
    click_at(cx, at.unwrap_or_else(|| panic!("a button named {label}")));
}

#[ui::test]
fn the_status_bar_buttons_clear_filters_and_show_hidden_rows(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    let core = Condition::Equals(Value::text("core"));
    with(&view, cx, |state, cx| {
        assert!(state.set_column_filter(&ColumnId::new("team"), Some(core), cx))
    });
    settle(cx);
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 4);
    press_named(cx, "Clear filters");
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 12, "the filter is gone");
    assert!(with(&view, cx, |state, _| state.column_filters().is_empty()));

    common::click(&view, cx, 2, 0, Modifiers::none());
    with(&view, cx, |state, cx| state.hide_selected_rows(cx));
    settle(cx);
    assert_eq!(with(&view, cx, |state, _| state.hidden_count()), 1);
    press_named(cx, "Show hidden rows");
    assert_eq!(with(&view, cx, |state, _| state.hidden_count()), 0);
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 12);
}

#[ui::test]
fn the_find_bar_closes_with_its_button(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 5);
    keys(cx, "secondary-shift-f");
    assert!(cx.debug_bounds("find-bar").is_some(), "the find bar is open");
    press_named(cx, "Close");
    assert!(cx.debug_bounds("find-bar").is_none(), "the button closes it");
    assert!(view.read_with(cx, |view, _| view.find_label()).is_none());
}

#[ui::test]
fn the_builder_closes_with_cancel_and_keeps_the_filter(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    let core = ColumnFilter::new("team", Condition::Equals(Value::text("core")));
    let kept = FilterTree::Group { any: false, parts: vec![FilterTree::Rule(core)] };
    with(&view, cx, |state, cx| assert!(state.set_filter_tree(Some(kept.clone()), cx)));
    settle(cx);
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 2, "the filter is set");
    common::press_entry(&view, cx, (0, 1), "Filter builder…");
    assert!(view.read_with(cx, |view, _| view.builder_open()));
    // The draft loses its only rule, which Cancel must not apply.
    let remove = cx.debug_bounds("builder-remove-0").expect("the rule's Remove button");
    click_at(cx, remove.center());
    assert!(cx.debug_bounds("builder-remove-0").is_none(), "the draft is empty");
    let cancel = cx.debug_bounds("builder-cancel").expect("a Cancel button");
    click_at(cx, cancel.center());
    assert!(!view.read_with(cx, |view, _| view.builder_open()), "Cancel closes the builder");
    assert_eq!(
        with(&view, cx, |state, _| state.filter_tree().cloned()),
        Some(kept),
        "the filter survives"
    );
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 2);
}
