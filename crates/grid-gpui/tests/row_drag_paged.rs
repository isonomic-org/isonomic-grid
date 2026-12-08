// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Moving rows over a paged source, in a headless window: refused
//! next to a row not loaded yet and at an end not known, and sent to
//! the source where asked otherwise.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{settle, table};
use grid_core::{SourceRequest, Value};
use grid_gpui::{GridEvent, GridState, GridView};
use grid_query::{DelayedSource, MemorySource, PagedConfig};
use ui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    settle(cx);
    out
}

/// The rows of the table, by number, as named.
fn rows(order: &[usize]) -> Vec<String> {
    order.iter().map(|row| format!("row {row:06}")).collect()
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

const LATENCY: u64 = 40;

/// A grid over a thousand rows behind a source on a test clock, with
/// the first rows loaded.
fn open_paged(
    cx: &mut TestAppContext,
) -> (DelayedSource<MemorySource>, Entity<GridView>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let source = DelayedSource::new(MemorySource::new(table(1_000)), LATENCY);
    let boxed: Box<dyn grid_core::PagedSource> = Box::new(source.clone());
    let config = PagedConfig { block_rows: 100, overscan_rows: 100, ..PagedConfig::default() };
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| GridState::paged_with(boxed, config, cx));
        let view = GridView::new(state, cx);
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
        view
    });
    settle(vcx);
    pump(&source, &view, vcx);
    (source, view, vcx)
}

fn pump(source: &DelayedSource<MemorySource>, view: &Entity<GridView>, cx: &mut VisualTestContext) {
    for _ in 0..200 {
        if source.waiting() == 0 {
            return;
        }
        source.advance(LATENCY);
        let now = source.now();
        with(view, cx, |state, cx| state.poll_source(now, cx));
    }
    panic!("the source never ran dry");
}

#[ui::test]
fn a_paged_move_next_to_a_row_not_loaded_is_refused(cx: &mut TestAppContext) {
    let (source, view, cx) = open_paged(cx);
    let refused = refusals(&view, cx);
    let missing =
        with(&view, cx, |state, _| (0..1_000).find(|row| !state.is_row_loaded(*row)).unwrap());
    with(&view, cx, |state, cx| {
        state.click(grid_interact::Cell { row: 0, column: 0 }, false, false, cx)
    });
    let sent = source.started().len();
    with(&view, cx, |state, cx| state.move_rows(missing, cx));
    assert_eq!(*refused.borrow(), ["the row to move next to is not loaded yet".to_owned()]);
    let edits = source.started().into_iter().skip(sent);
    assert_eq!(edits.filter(|(_, request)| matches!(request, SourceRequest::Apply(_))).count(), 0);
    // Above a loaded row, the move is sent, and lands there.
    with(&view, cx, |state, cx| state.move_rows(3, cx));
    pump(&source, &view, cx);
    assert_eq!(refused.borrow().len(), 1);
    let stored: Vec<Value> =
        (0..3).map(|row| source.with(|source| source.table().get(row, 0))).collect();
    let expected: Vec<Value> = rows(&[1, 2, 0]).iter().map(|name| Value::text(name)).collect();
    assert_eq!(stored, expected);
}

#[ui::test]
fn a_paged_move_to_an_end_not_known_is_refused(cx: &mut TestAppContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let source = DelayedSource::new(MemorySource::new(table(1_000)), LATENCY);
    source.hide_count(true);
    let boxed: Box<dyn grid_core::PagedSource> = Box::new(source.clone());
    let config = PagedConfig { block_rows: 100, overscan_rows: 100, ..PagedConfig::default() };
    let (view, cx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| GridState::paged_with(boxed, config, cx));
        let view = GridView::new(state, cx);
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
        view
    });
    settle(cx);
    pump(&source, &view, cx);
    let refused = refusals(&view, cx);
    let (total, laid) = with(&view, cx, |state, _| (state.row_total(), state.row_count()));
    assert!(!matches!(total, grid_core::Count::Exact(_)), "the count is not known: {total:?}");
    let sent = source.started().len();
    with(&view, cx, |state, cx| state.move_rows(laid, cx));
    assert_eq!(*refused.borrow(), ["the end of the rows is not known yet".to_owned()]);
    let edits = source.started().into_iter().skip(sent);
    assert_eq!(edits.filter(|(_, request)| matches!(request, SourceRequest::Apply(_))).count(), 0);
}
