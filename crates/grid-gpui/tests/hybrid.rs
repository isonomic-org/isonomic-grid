// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A grid over a source that only filters: the engine sorts over the
//! source's rows, loaded whole, and the grid shows the sort as if the
//! source ran it.

extern crate ui as gpui;

mod common;

use common::{settle, table, text};
use grid_core::*;
use grid_gpui::{GridState, GridView};
use grid_query::{DelayedSource, HybridConfig, HybridSource, MemorySource, PagedConfig};
use ui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};

/// A source that filters and takes edits, nothing more.
struct Filters(MemorySource);

impl DataSource for Filters {
    fn schema(&self) -> &[ColumnSpec] {
        self.0.schema()
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities { filter: true, edit: true, exact_count: true, ..Capabilities::default() }
    }
    fn fetch(&mut self, request: &FetchRequest) -> Result<Page, SourceError> {
        self.0.fetch(request)
    }
    fn apply(&mut self, edits: &[Edit]) -> Result<Vec<Change>, SourceError> {
        self.0.apply(edits)
    }
    fn changes(&mut self) -> Vec<Change> {
        self.0.changes()
    }
}

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    settle(cx);
    out
}

fn pump(source: &DelayedSource<Filters>, view: &Entity<GridView>, cx: &mut VisualTestContext) {
    for _ in 0..50 {
        source.advance(10);
        let now = source.now();
        with(view, cx, |state, cx| state.poll_source(now, cx));
    }
}

#[ui::test]
fn the_engine_sorts_what_the_source_cannot(cx: &mut TestAppContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let source = DelayedSource::new(Filters(MemorySource::new(table(50))), 10);
    let hybrid = HybridSource::new(source.clone(), HybridConfig::default().with_block(16));
    let boxed: Box<dyn PagedSource> = Box::new(hybrid);
    let config = PagedConfig { block_rows: 20, overscan_rows: 20, ..PagedConfig::default() };
    let (view, cx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| GridState::paged_with(boxed, config, cx));
        let view = GridView::new(state, cx);
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
        view
    });
    settle(cx);
    pump(&source, &view, cx);
    assert_eq!(text(&view, cx, 0, 2), "50");

    let query =
        ViewQuery { sort: vec![SortKey::new("n", Direction::Ascending)], ..ViewQuery::default() };
    with(&view, cx, |state, cx| state.set_query(query, cx));
    pump(&source, &view, cx);
    assert_eq!(text(&view, cx, 0, 2), "1");
    assert_eq!(text(&view, cx, 1, 2), "2");
    assert_eq!(with(&view, cx, |state, _| state.row_total()), Count::Exact(50));
}
