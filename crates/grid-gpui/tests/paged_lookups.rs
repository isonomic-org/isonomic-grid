// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Find and the filter menus' checklists over a paged source, across
//! rows that are not loaded. The source's clock moves only when a test
//! moves it.

extern crate ui as gpui;

mod common;

use common::{active, click, keys, settle, table, text};
use grid_core::*;
use grid_gpui::{GridState, GridView, Lookup};
use grid_interact::Cell;
use grid_query::{DelayedSource, MemorySource, PagedConfig};
use ui::{AppContext as _, Entity, Focusable as _, Modifiers, TestAppContext, VisualTestContext};

type Source = DelayedSource<MemorySource>;

const LATENCY: u64 = 40;

fn open_source(
    cx: &mut TestAppContext,
    source: Box<dyn PagedSource>,
) -> (Entity<GridView>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let config = PagedConfig { block_rows: 100, overscan_rows: 100, ..PagedConfig::default() };
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| GridState::paged_with(source, config, cx));
        let view = GridView::new(state, cx);
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
        view
    });
    settle(vcx);
    (view, vcx)
}

fn open(
    cx: &mut TestAppContext,
    rows: usize,
) -> (Source, Entity<GridView>, &mut VisualTestContext) {
    let source = DelayedSource::new(MemorySource::new(table(rows)), LATENCY);
    let (view, cx) = open_source(cx, Box::new(source.clone()));
    (source, view, cx)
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

fn pump(source: &Source, view: &Entity<GridView>, cx: &mut VisualTestContext) {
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

fn label(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |view, _| view.find_label())
}

/// A source that neither lists values nor finds.
struct Plain(Source);

impl PagedSource for Plain {
    fn schema(&self) -> &[ColumnSpec] {
        self.0.schema()
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities { facet: false, find: false, ..self.0.capabilities() }
    }
    fn start(&mut self, id: RequestId, request: SourceRequest) {
        self.0.start(id, request);
    }
    fn poll(&mut self) -> Vec<(RequestId, SourceReply)> {
        self.0.poll()
    }
}

#[ui::test]
fn find_goes_to_a_row_not_loaded_and_loads_it(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 10_000);
    pump(&source, &view, cx);
    assert!(with(&view, cx, |state, _| !state.is_row_loaded(9_000)));
    keys(cx, "secondary-shift-f");
    cx.simulate_input("ROW 009000");
    settle(cx);
    // The count is the source's to give.
    assert_eq!(label(&view, cx).as_deref(), Some("Finding…"));
    pump(&source, &view, cx);
    assert_eq!(label(&view, cx).as_deref(), Some("1 match"));
    keys(cx, "enter");
    assert_eq!(label(&view, cx).as_deref(), Some("Finding…"));
    pump(&source, &view, cx);
    assert_eq!(label(&view, cx).as_deref(), Some("1 of 1"));
    assert_eq!(active(&view, cx), Cell { row: 9_000, column: 0 });
    // Brought into view, fetched, and the selection is on its row.
    assert!(view.read_with(cx, |view, _| view.visible_rows()).contains(&9_000));
    pump(&source, &view, cx);
    assert_eq!(text(&view, cx, 9_000, 0), "row 009000");
    let id = with(&view, cx, |state, _| state.row_id(9_000));
    assert!(id.is_some());
    assert_eq!(active(&view, cx), Cell { row: 9_000, column: 0 });
}

#[ui::test]
fn find_steps_and_wraps_over_every_row(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 3_000);
    pump(&source, &view, cx);
    keys(cx, "secondary-shift-f");
    // "row 000999", "row 001999" and "row 002999".
    cx.simulate_input("999");
    settle(cx);
    pump(&source, &view, cx);
    assert_eq!(label(&view, cx).as_deref(), Some("3 matches"));
    for (row, place) in [(999, 1), (1_999, 2), (2_999, 3), (999, 1)] {
        keys(cx, "enter");
        pump(&source, &view, cx);
        assert_eq!(active(&view, cx), Cell { row, column: 0 });
        assert_eq!(label(&view, cx), Some(format!("{place} of 3")));
    }
    keys(cx, "shift-enter");
    pump(&source, &view, cx);
    assert_eq!(active(&view, cx), Cell { row: 2_999, column: 0 });
}

#[ui::test]
fn find_over_a_source_that_does_not_find_looks_through_the_loaded_rows(cx: &mut TestAppContext) {
    let source = DelayedSource::new(MemorySource::new(table(10_000)), LATENCY);
    let (view, cx) = open_source(cx, Box::new(Plain(source.clone())));
    pump(&source, &view, cx);
    keys(cx, "secondary-shift-f");
    cx.simulate_input("row 0000");
    settle(cx);
    // Rows 0 to 99 hold it; the first two blocks are loaded.
    assert_eq!(label(&view, cx).as_deref(), Some("100 matches in loaded rows"));
    keys(cx, "enter");
    assert_eq!(active(&view, cx), Cell { row: 0, column: 0 });
    assert_eq!(label(&view, cx).as_deref(), Some("1 of 100 in loaded rows"));
    keys(cx, "enter");
    assert_eq!(active(&view, cx), Cell { row: 1, column: 0 });
    assert_eq!(source.waiting(), 0, "nothing was asked of the source");
}

#[ui::test]
fn the_checklist_waits_for_the_values_of_every_row(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 10_000);
    pump(&source, &view, cx);
    click(&view, cx, 0, 1, Modifiers::default());
    keys(cx, "alt-down");
    assert!(view.read_with(cx, |view, _| view.filter_menu_waiting()));
    assert!(cx.debug_bounds("filter-values-loading").is_some());
    assert!(cx.debug_bounds("filter-all").is_none());
    pump(&source, &view, cx);
    common::frame(&view, cx);
    assert!(!view.read_with(cx, |view, _| view.filter_menu_waiting()));
    let values = view.read_with(cx, |view, _| view.filter_menu_values());
    let counted = [("apps", 3_333), ("core", 3_334), ("infra", 3_333)];
    let counted: Vec<_> = counted.iter().map(|(team, n)| (team.to_string(), *n, true)).collect();
    assert_eq!(values, counted);
    // A needle asks again.
    let bounds = cx.debug_bounds("filter-needle").unwrap();
    cx.simulate_click(bounds.center(), Modifiers::default());
    cx.simulate_input("INF");
    settle(cx);
    assert!(view.read_with(cx, |view, _| view.filter_menu_waiting()));
    pump(&source, &view, cx);
    common::frame(&view, cx);
    let values = view.read_with(cx, |view, _| view.filter_menu_values());
    assert_eq!(values, [("infra".to_string(), 3_333, true)]);
}

#[ui::test]
fn the_counts_follow_the_other_filters_on_the_source(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 9_000);
    pump(&source, &view, cx);
    with(&view, cx, |state, cx| {
        state.set_column_filter(&ColumnId::new("n"), Some(Condition::AtMost(Value::Int(6))), cx)
    });
    pump(&source, &view, cx);
    assert_eq!(with(&view, cx, |state, _| state.facet_lookup(1, "")), Lookup::Waiting);
    pump(&source, &view, cx);
    let Lookup::Ready(facet) = with(&view, cx, |state, _| state.facet_lookup(1, "")) else {
        panic!("no values");
    };
    assert_eq!(facet.rows, 6);
    assert_eq!(facet.values.iter().map(|(_, n)| *n).collect::<Vec<_>>(), [2, 2, 2]);
    // The request carried the other column's filter, not this one's.
    let asked = source.started().into_iter().rev().find_map(|(_, request)| match request {
        SourceRequest::Facet(facet) => Some(facet),
        _ => None,
    });
    let asked = asked.unwrap();
    assert_eq!(asked.column, ColumnId::new("team"));
    assert!(asked.query.filter.is_some());
}

#[ui::test]
fn a_source_that_does_not_list_values_leaves_the_checklist_out(cx: &mut TestAppContext) {
    let source = DelayedSource::new(MemorySource::new(table(500)), LATENCY);
    let (view, cx) = open_source(cx, Box::new(Plain(source.clone())));
    pump(&source, &view, cx);
    click(&view, cx, 0, 1, Modifiers::default());
    keys(cx, "alt-down");
    let why = view.read_with(cx, |view, _| view.filter_menu_unlisted());
    assert_eq!(why.as_deref(), Some("the source does not list this column's values"));
    assert!(cx.debug_bounds("filter-values-unlisted").is_some());
    assert!(cx.debug_bounds("filter-value-0").is_none());
    assert_eq!(source.waiting(), 0);
    // The other conditions still work.
    assert!(with(&view, cx, |state, cx| {
        state.set_column_filter(
            &ColumnId::new("team"),
            Some(Condition::Equals(Value::text("core"))),
            cx,
        )
    }));
}

#[ui::test]
fn a_find_answer_for_an_older_query_is_dropped(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 2_000);
    pump(&source, &view, cx);
    keys(cx, "secondary-shift-f");
    cx.simulate_input("row 001500");
    settle(cx);
    pump(&source, &view, cx);
    keys(cx, "enter");
    // The query changes before the answer comes.
    with(&view, cx, |state, cx| state.sort_by(2, cx));
    pump(&source, &view, cx);
    assert_eq!(active(&view, cx), Cell { row: 0, column: 0 });
}

#[ui::test]
fn closing_the_find_bar_drops_the_find_that_waits(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 2_000);
    pump(&source, &view, cx);
    keys(cx, "secondary-shift-f");
    cx.simulate_input("row 001500");
    settle(cx);
    pump(&source, &view, cx);
    keys(cx, "enter escape");
    pump(&source, &view, cx);
    assert_eq!(active(&view, cx), Cell { row: 0, column: 0 });
}
