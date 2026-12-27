// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A column with a comparator sorts over a paged source only when the
//! source says it sorts by that comparator.

extern crate ui as gpui;

mod common;
mod paged_support;

use std::cmp::Ordering;

use grid_core::*;
use grid_gpui::{GridState, GridView};
use grid_query::{DelayedSource, MemorySource, PagedConfig};
use paged_support::{LATENCY, Source, pump, with};
use ui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};

fn longest_first(a: &Value, b: &Value) -> Ordering {
    format!("{b:?}").len().cmp(&format!("{a:?}").len())
}

fn source() -> Source {
    let mut name = ColumnSpec::new("name", "Name", ColumnType::Text);
    name.comparator = Some("longest_first".into());
    let mut table = Table::new(vec![name, ColumnSpec::new("n", "N", ColumnType::Int)]);
    table.register_comparator("longest_first", longest_first);
    for index in 0..30 {
        table.push(&[Value::text(&"x".repeat(index + 1)), Value::Int(index as i64)]).unwrap();
    }
    DelayedSource::new(MemorySource::new(table), LATENCY)
}

struct Sorts(Source, bool);

impl PagedSource for Sorts {
    fn schema(&self) -> &[ColumnSpec] {
        self.0.schema()
    }
    fn capabilities(&self) -> Capabilities {
        self.0.capabilities()
    }
    fn start(&mut self, id: RequestId, request: SourceRequest) {
        self.0.start(id, request);
    }
    fn poll(&mut self) -> Vec<(RequestId, SourceReply)> {
        self.0.poll()
    }
    fn sorts_by(&self, comparator: &str) -> bool {
        self.1 && comparator == "longest_first"
    }
}

fn open(
    cx: &mut TestAppContext,
    sorts: bool,
) -> (Source, Entity<GridView>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let source = source();
    let boxed: Box<dyn PagedSource> = Box::new(Sorts(source.clone(), sorts));
    let config = PagedConfig { block_rows: 100, overscan_rows: 100, ..PagedConfig::default() };
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| GridState::paged_with(boxed, config, cx));
        let view = GridView::new(state, cx);
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
        view
    });
    common::settle(vcx);
    pump(&source, &view, vcx);
    (source, view, vcx)
}

#[ui::test]
fn a_source_that_sorts_by_the_comparator_is_given_the_sort(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, true);
    assert!(with(&view, cx, |state, _| state.can_sort(0)));
    with(&view, cx, |state, cx| state.sort_by(0, cx));
    pump(&source, &view, cx);
    assert_eq!(with(&view, cx, |state, _| state.query().sort.len()), 1);
    assert_eq!(common::text(&view, cx, 0, 0), "x".repeat(30), "longest first");
}

#[ui::test]
fn a_source_that_does_not_is_not_offered_it(cx: &mut TestAppContext) {
    let (_, view, cx) = open(cx, false);
    assert!(!with(&view, cx, |state, _| state.can_sort(0)));
    assert!(with(&view, cx, |state, _| state.can_sort(1)));
    with(&view, cx, |state, cx| state.sort_by(0, cx));
    assert!(with(&view, cx, |state, _| state.query().sort.is_empty()));
}
