// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A paged source that fails to load rows: one banner with the
//! reason and a retry that asks again at once, the view kept.

extern crate ui as gpui;

mod common;
mod paged_support;

use common::{click, settle, table, text};
use grid_gpui::SHOWN_REASON_CHARS;
use grid_query::{DelayedSource, MemorySource, PagedConfig};
use paged_support::*;
use ui::{AppContext as _, Focusable as _, Modifiers, TestAppContext, VisualTestContext};

fn press(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is not drawn"));
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::none());
    cx.simulate_click(bounds.center(), Modifiers::none());
    settle(cx);
}

#[ui::test]
fn a_failed_load_shows_one_banner_and_a_retry_keeps_the_view(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 2_000);
    assert!(cx.debug_bounds("grid-load-error").is_none());
    click(&view, cx, 3, 1, Modifiers::none());
    // Rows far down fail, over several blocks at once.
    source.fail_fetches(Some("offline"));
    with(&view, cx, |state, cx| state.scroll_to(0.0, 1e9, cx));
    pump(&source, &view, cx);
    let failure = with(&view, cx, |state, _| {
        state.load_failure().map(|(why, tries)| (why.to_owned(), tries))
    });
    assert_eq!(failure, Some(("the source failed: offline".to_owned(), 1)));
    assert!(cx.debug_bounds("grid-load-error").is_some(), "one banner");
    // A retry asks at once, before the retry delay; failing again, it
    // counts the tries.
    let asked = source.started().len();
    press(cx, "grid-load-retry");
    assert!(source.started().len() > asked, "asked again at once");
    // Until the answer comes the button is busy: pressed again, it
    // asks nothing more.
    assert!(with(&view, cx, |state, _| state.is_retrying()));
    let asked = source.started().len();
    press(cx, "grid-load-retry");
    assert_eq!(source.started().len(), asked, "a busy retry asks nothing");
    pump(&source, &view, cx);
    assert!(!with(&view, cx, |state, _| state.is_retrying()), "the answer ends it");
    let tries = with(&view, cx, |state, _| state.load_failure().map(|(_, tries)| tries));
    assert_eq!(tries, Some(2));
    // Back up, the retry loads the rows, the banner goes, and the
    // selection is where it was.
    source.fail_fetches(None);
    press(cx, "grid-load-retry");
    pump(&source, &view, cx);
    assert!(with(&view, cx, |state, _| state.load_failure().is_none()));
    assert!(cx.debug_bounds("grid-load-error").is_none());
    let active = view.read_with(cx, |view, cx| view.state().read(cx).selection().active);
    assert_eq!((active.row, active.column), (3, 1));
    assert_eq!(text(&view, cx, 1_999, 0), "row 001999");
}

#[ui::test]
fn a_long_reason_is_cut_for_the_banner_and_kept_whole(cx: &mut TestAppContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let source = DelayedSource::new(MemorySource::new(table(50)), LATENCY);
    let long = "x".repeat(1 << 20);
    source.fail_fetches(Some(&long));
    let boxed: Box<dyn grid_core::PagedSource> = Box::new(source.clone());
    let (view, cx) = cx.add_window_view(move |window, cx| {
        let state =
            cx.new(|cx| grid_gpui::GridState::paged_with(boxed, PagedConfig::default(), cx));
        let view = grid_gpui::GridView::new(state, cx);
        window.focus(&view.focus_handle(cx), cx);
        view
    });
    settle(cx);
    pump(&source, &view, cx);
    let whole = with(&view, cx, |state, _| state.load_failure().map(|(why, _)| why.len()));
    assert!(whole.is_some_and(|len| len > 1 << 20));
    let banner = cx.debug_bounds("grid-load-error").expect("the banner");
    let window = cx.update(|window, _| window.viewport_size());
    assert!(banner.size.height < window.height, "cut to {SHOWN_REASON_CHARS} characters");
}

#[ui::test]
fn the_banner_copies_the_whole_reason(cx: &mut TestAppContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let source = DelayedSource::new(MemorySource::new(table(50)), LATENCY);
    let long = "y".repeat(SHOWN_REASON_CHARS * 3);
    source.fail_fetches(Some(&long));
    let boxed: Box<dyn grid_core::PagedSource> = Box::new(source.clone());
    let (view, cx) = cx.add_window_view(move |window, cx| {
        let state =
            cx.new(|cx| grid_gpui::GridState::paged_with(boxed, PagedConfig::default(), cx));
        let view = grid_gpui::GridView::new(state, cx);
        window.focus(&view.focus_handle(cx), cx);
        view
    });
    settle(cx);
    // While loads go well there is nothing to copy.
    assert!(!view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.copy_load_failure(cx))));
    pump(&source, &view, cx);
    press(cx, "grid-load-copy");
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied, Some(format!("the source failed: {long}")), "the whole reason, not cut");
    let said = with(&view, cx, |state, _| state.last_announcement().map(str::to_owned));
    assert_eq!(said.as_deref(), Some("Reason copied"));
    // From the keys: the cell menu's last entry copies it too.
    cx.update(|_, cx| cx.write_to_clipboard(ui::ClipboardItem::new_string("other".into())));
    common::keys(cx, "shift-f10");
    common::keys(cx, "up enter");
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied, Some(format!("the source failed: {long}")));
}

#[ui::test]
fn the_cell_menu_copies_the_reason_while_loads_fail(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 2_000);
    source.fail_fetches(Some("offline"));
    with(&view, cx, |state, cx| state.scroll_to(0.0, 1e9, cx));
    pump(&source, &view, cx);
    common::press_entry(&view, cx, (1_999, 0), "Copy load error");
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some("the source failed: offline"));
}
