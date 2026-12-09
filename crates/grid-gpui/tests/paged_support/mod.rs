// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A grid in a headless window over rows behind a source whose clock
//! only the test moves.
#![allow(dead_code)]

use std::cell::RefCell;
use std::rc::Rc;

use grid_core::Value;
use grid_gpui::{GridEvent, GridState, GridView};
use grid_query::{DelayedSource, MemorySource, PagedConfig};
use ui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};

use crate::common::{settle, table};

pub type Source = DelayedSource<MemorySource>;

pub const LATENCY: u64 = 40;

/// A grid over `rows` rows of the common table, with the first rows
/// loaded.
pub fn open(
    cx: &mut TestAppContext,
    rows: usize,
) -> (Source, Entity<GridView>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let source = DelayedSource::new(MemorySource::new(table(rows)), LATENCY);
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

pub fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    settle(cx);
    out
}

/// Lets the source answer, and the grid draw, until nothing waits.
pub fn pump(source: &Source, view: &Entity<GridView>, cx: &mut VisualTestContext) {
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

/// Every reason the grid refuses something, from now on.
pub fn refusals(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Rc<RefCell<Vec<String>>> {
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

/// A cell the source holds, by its place in the source's own order
/// and the column's place in the schema.
pub fn stored(source: &Source, row: usize, column: usize) -> Value {
    source.with(|source| source.table().get(row, column))
}

/// The names of the source's first rows, in its own order.
pub fn stored_names(source: &Source, rows: usize) -> Vec<String> {
    (0..rows).map(|row| stored(source, row, 0).as_str().unwrap_or_default().to_owned()).collect()
}

/// The names of the table's rows, by number.
pub fn names(order: &[usize]) -> Vec<String> {
    order.iter().map(|row| format!("row {row:06}")).collect()
}

/// How many batches of edits the source has been sent.
pub fn batches(source: &Source) -> usize {
    let started = source.started();
    started
        .iter()
        .filter(|(_, request)| matches!(request, grid_core::SourceRequest::Apply(_)))
        .count()
}
