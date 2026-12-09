// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Copy, export, select-all and bulk edits over a paged source, across
//! rows that are not loaded. The source's clock moves only when a test
//! moves it.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{click, keys, settle, table};
use grid_core::*;
use grid_formats::ExportOptions;
use grid_gpui::{GridEvent, GridState, GridView};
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

fn events(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Rc<RefCell<Vec<GridEvent>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let events = seen.clone();
    let state = view.read_with(cx, |view, _| view.state().clone());
    cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &GridEvent, _| events.borrow_mut().push(event.clone()))
            .detach()
    });
    seen
}

fn refusals(events: &Rc<RefCell<Vec<GridEvent>>>) -> Vec<String> {
    let events = events.borrow();
    let refused = events.iter().filter_map(|event| match event {
        GridEvent::Refused(why) => Some(why.clone()),
        _ => None,
    });
    refused.collect()
}

fn clipboard(cx: &mut VisualTestContext) -> Option<String> {
    cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()))
}

fn edits_sent(source: &Source) -> usize {
    let started = source.started();
    started.iter().filter(|(_, request)| matches!(request, SourceRequest::Apply(_))).count()
}

/// What `export_text_with` hands back, once it does.
type Exported = Rc<RefCell<Option<Result<grid_formats::Export, String>>>>;

fn export(view: &Entity<GridView>, cx: &mut VisualTestContext, options: ExportOptions) -> Exported {
    let out: Exported = Rc::new(RefCell::new(None));
    let into = out.clone();
    with(view, cx, move |state, cx| {
        state.export_text_with(options, cx, move |export, _| *into.borrow_mut() = Some(export))
    });
    out
}

#[ui::test]
fn copying_everything_fetches_the_rows_not_loaded(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 1_000);
    pump(&source, &view, cx);
    cx.write_to_clipboard(ui::ClipboardItem::new_string("before".into()));
    click(&view, cx, 0, 0, Modifiers::default());
    keys(cx, "secondary-a secondary-c");
    // Nothing is written until every row is in.
    assert_eq!(clipboard(cx).as_deref(), Some("before"));
    pump(&source, &view, cx);
    let copied = clipboard(cx).unwrap();
    let lines: Vec<&str> = copied.lines().collect();
    assert_eq!(lines.len(), 1_000);
    assert_eq!(lines[0], "row 000000\tcore\t1000");
    assert_eq!(lines[999], "row 000999\tcore\t1");
    // The rows on screen were not dropped for it.
    assert!(with(&view, cx, |state, _| state.is_row_loaded(0)));
}

#[ui::test]
fn a_copy_that_fails_copies_nothing_and_says_why(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 1_000);
    pump(&source, &view, cx);
    let seen = events(&view, cx);
    cx.write_to_clipboard(ui::ClipboardItem::new_string("before".into()));
    click(&view, cx, 0, 0, Modifiers::default());
    keys(cx, "secondary-a secondary-c");
    source.fail_fetches(Some("offline"));
    pump(&source, &view, cx);
    assert_eq!(clipboard(cx).as_deref(), Some("before"));
    assert_eq!(refusals(&seen), ["could not copy: the source failed: offline"]);
}

#[ui::test]
fn a_copy_of_loaded_rows_is_written_at_once(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 1_000);
    pump(&source, &view, cx);
    click(&view, cx, 2, 0, Modifiers::default());
    click(&view, cx, 4, 1, Modifiers::shift());
    keys(cx, "secondary-c");
    let lines = "row 000002\tinfra\nrow 000003\tcore\nrow 000004\tapps\n";
    assert_eq!(clipboard(cx).as_deref(), Some(lines));
    assert_eq!(source.waiting(), 0);
}

#[ui::test]
fn export_brings_every_row_of_the_query(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 2_500);
    pump(&source, &view, cx);
    with(&view, cx, |state, cx| {
        state.set_column_filter(
            &ColumnId::new("team"),
            Some(Condition::Equals(Value::text("apps"))),
            cx,
        )
    });
    pump(&source, &view, cx);
    let out = export(&view, cx, ExportOptions::file());
    assert!(out.borrow().is_none(), "not yet");
    pump(&source, &view, cx);
    let export = out.borrow_mut().take().unwrap().unwrap();
    assert_eq!((export.rows, export.truncated), (833, false));
    let lines: Vec<&str> = export.text.lines().collect();
    assert_eq!(lines[0], "Name,Team,N");
    assert_eq!(lines[1], "row 000001,apps,2499");
    assert_eq!(lines.len(), 834);
}

#[ui::test]
fn an_export_past_the_gather_limit_is_cut_short_and_says_so(cx: &mut TestAppContext) {
    let source = DelayedSource::new(MemorySource::new(table(1_000)), LATENCY);
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let config = PagedConfig { block_rows: 100, max_gather_rows: 300, ..PagedConfig::default() };
    let boxed: Box<dyn PagedSource> = Box::new(source.clone());
    let (view, cx) = cx.add_window_view(move |_, cx| {
        let state = cx.new(|cx| GridState::paged_with(boxed, config, cx));
        GridView::new(state, cx)
    });
    settle(cx);
    pump(&source, &view, cx);
    let out = export(&view, cx, ExportOptions::file());
    pump(&source, &view, cx);
    let export = out.borrow_mut().take().unwrap().unwrap();
    assert_eq!((export.rows, export.truncated), (300, true));
}

#[ui::test]
fn an_export_is_all_or_nothing_when_the_rows_move(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 2_000);
    pump(&source, &view, cx);
    let out = export(&view, cx, ExportOptions::file());
    with(&view, cx, |state, cx| state.sort_by(2, cx));
    pump(&source, &view, cx);
    let failed = out.borrow_mut().take().unwrap();
    let why =
        "could not export: the source failed: the rows changed while they were being gathered";
    assert_eq!(failed, Err(why.to_owned()));
}

#[ui::test]
fn bulk_edits_over_rows_not_loaded_are_refused(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 1_000);
    pump(&source, &view, cx);
    let seen = events(&view, cx);
    click(&view, cx, 0, 0, Modifiers::default());
    keys(cx, "secondary-a delete");
    keys(cx, "secondary-x");
    keys(cx, "secondary-d");
    assert_eq!(
        refusals(&seen),
        [
            "cannot clear rows that are not loaded",
            "cannot cut rows that are not loaded",
            "cannot fill rows that are not loaded",
        ]
    );
    with(&view, cx, |state, cx| state.paste_text("x", cx));
    assert_eq!(
        refusals(&seen).last().map(String::as_str),
        Some("cannot paste over rows that are not loaded")
    );
    // Deleting rows too: only the loaded ones would go.
    assert_eq!(with(&view, cx, |state, cx| state.delete_rows(cx)), 0);
    assert_eq!(
        refusals(&seen).last().map(String::as_str),
        Some("cannot delete rows that are not loaded")
    );
    assert_eq!(edits_sent(&source), 0);
    // Over loaded rows they go ahead.
    click(&view, cx, 1, 0, Modifiers::default());
    click(&view, cx, 3, 0, Modifiers::shift());
    keys(cx, "delete");
    assert_eq!(edits_sent(&source), 1);
}
