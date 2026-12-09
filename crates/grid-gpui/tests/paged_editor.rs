// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! An open editor over a paged source, held on its row by ID: it keeps
//! its text while the row is not loaded, comes back on the row when it
//! is, and closes, writing nothing, only once the row is known gone.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{settle, table};
use grid_core::*;
use grid_gpui::{GridEvent, GridState, GridView};
use grid_interact::Cell;
use grid_query::{DelayedSource, MemorySource, PagedConfig};
use ui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};

type Source = DelayedSource<MemorySource>;

const LATENCY: u64 = 40;

/// A grid over `rows` rows that keeps few of them, so scrolling far
/// drops the first ones from memory.
fn open(
    cx: &mut TestAppContext,
    rows: usize,
) -> (Source, Entity<GridView>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let source = DelayedSource::new(MemorySource::new(table(rows)), LATENCY);
    let config = PagedConfig {
        block_rows: 100,
        overscan_rows: 100,
        max_rows: 300,
        ..PagedConfig::default()
    };
    let boxed: Box<dyn PagedSource> = Box::new(source.clone());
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

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    settle(cx);
    out
}

/// Lets the source answer, and the grid draw, until nothing waits.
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

fn refusals(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Rc<RefCell<Vec<String>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let refused = seen.clone();
    let state = view.read_with(cx, |view, _| view.state().clone());
    cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &GridEvent, _| {
            if let GridEvent::Refused(why) = event {
                refused.borrow_mut().push(why.clone());
            }
        })
        .detach()
    });
    seen
}

/// Starts typing over the name of the row at a view position.
fn edit(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize, text: &str) -> RowId {
    with(view, cx, |state, cx| {
        state.click(Cell { row, column: 0 }, false, false, cx);
        state.begin_edit(Some(text), cx);
        state.row_id(row).unwrap()
    })
}

/// The editor's text, its cell and whether it is drawn; `None` once
/// it closed.
fn editor(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Option<(String, Cell, bool)> {
    with(view, cx, |state, _| {
        state.editing().map(|editing| (editing.text().to_owned(), editing.cell, editing.is_shown()))
    })
}

fn name(source: &Source, row: usize) -> Value {
    source.with(|source| source.table().get(row, 0))
}

fn edits_sent(source: &Source) -> usize {
    let started = source.started();
    started.iter().filter(|(_, request)| matches!(request, SourceRequest::Apply(_))).count()
}

#[ui::test]
fn the_editor_keeps_its_text_through_a_sort_and_lands_on_its_row(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 150);
    let seen = refusals(&view, cx);
    let id = edit(&view, cx, 3, "draft");
    // N runs against the rows' own order, so sorting by it turns them
    // around; until the source answers, no row is loaded.
    with(&view, cx, |state, cx| state.sort_by(2, cx));
    assert_eq!(editor(&view, cx), Some(("draft".into(), Cell { row: 3, column: 0 }, false)));

    // A commit now is refused: the row is not loaded, and nothing is
    // sent, to it or to the row that comes to where it was.
    assert!(!with(&view, cx, |state, cx| state.commit_edit(cx)));
    assert_eq!(*seen.borrow(), ["the row being edited is not loaded"]);
    let error = with(&view, cx, |state, _| state.editing().and_then(|e| e.error.clone()));
    assert_eq!(error.as_deref(), Some("the row being edited is not loaded"));
    assert_eq!(edits_sent(&source), 0);

    pump(&source, &view, cx);
    assert_eq!(editor(&view, cx), Some(("draft".into(), Cell { row: 146, column: 0 }, true)));
    assert_eq!(common::active(&view, cx), Cell { row: 146, column: 0 });
    assert_eq!(with(&view, cx, |state, _| state.row_id(146)), Some(id));
    assert_eq!(
        view.update(cx, |view, cx| view.drawn_text(3, 0, cx)).as_deref(),
        Some("row 000146")
    );

    assert!(with(&view, cx, |state, cx| state.commit_edit(cx)));
    pump(&source, &view, cx);
    assert_eq!(name(&source, 3), Value::text("draft"));
    assert_eq!(name(&source, 146), Value::text("row 000146"));
}

#[ui::test]
fn the_editor_waits_while_its_rows_are_dropped_from_memory(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 100_000);
    let id = edit(&view, cx, 3, "draft");
    with(&view, cx, |state, cx| state.scroll_to(0.0, 1.0e6, cx));
    pump(&source, &view, cx);
    assert!(with(&view, cx, |state, _| !state.is_row_loaded(3)), "the first rows were dropped");
    assert_eq!(editor(&view, cx), Some(("draft".into(), Cell { row: 3, column: 0 }, false)));

    with(&view, cx, |state, cx| state.scroll_to(0.0, 0.0, cx));
    pump(&source, &view, cx);
    assert_eq!(editor(&view, cx), Some(("draft".into(), Cell { row: 3, column: 0 }, true)));
    assert_eq!(with(&view, cx, |state, _| state.row_id(3)), Some(id));
    assert!(with(&view, cx, |state, cx| state.commit_edit(cx)));
    pump(&source, &view, cx);
    assert_eq!(name(&source, 3), Value::text("draft"));
}

#[ui::test]
fn the_editor_closes_without_writing_when_the_source_deletes_its_row(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 100_000);
    let id = edit(&view, cx, 3, "draft");
    with(&view, cx, |state, cx| state.scroll_to(0.0, 1.0e6, cx));
    pump(&source, &view, cx);
    assert_eq!(editor(&view, cx).map(|(.., shown)| shown), Some(false));

    // Another party deletes the row while it is not loaded.
    source.with(|source| source.apply(&[Edit::DeleteRow { row: id }]).unwrap());
    let now = source.now();
    with(&view, cx, |state, cx| state.poll_source(now, cx));
    assert_eq!(editor(&view, cx), None);
    with(&view, cx, |state, cx| state.scroll_to(0.0, 0.0, cx));
    pump(&source, &view, cx);
    assert_eq!(editor(&view, cx), None);
    assert_eq!(edits_sent(&source), 0);
    assert_eq!(name(&source, 3), Value::text("row 000004"), "the row after it is as it was");

    // A loaded row deleted closes its editor too.
    edit(&view, cx, 5, "other");
    let row = with(&view, cx, |state, _| state.row_id(5)).unwrap();
    source.with(|source| source.apply(&[Edit::DeleteRow { row }]).unwrap());
    let now = source.now();
    with(&view, cx, |state, cx| state.poll_source(now, cx));
    assert_eq!(editor(&view, cx), None);
    pump(&source, &view, cx);
    assert_eq!(edits_sent(&source), 0);
}

#[ui::test]
fn the_editor_closes_once_every_row_of_the_query_is_loaded_without_it(cx: &mut TestAppContext) {
    // Ten thousand rows match and few are loaded: the row may be among
    // the others, so the editor waits.
    let (source, view, cx) = open(cx, 100_000);
    edit(&view, cx, 3, "draft");
    with(&view, cx, |state, cx| state.set_search("row 01", cx));
    pump(&source, &view, cx);
    assert_eq!(with(&view, cx, |state, _| state.row_total()), Count::Exact(10_000));
    assert_eq!(
        editor(&view, cx).map(|(text, _, shown)| (text, shown)),
        Some(("draft".into(), false))
    );
    // Every matching row is loaded and it is not one of them: gone.
    with(&view, cx, |state, cx| state.set_search("row 0100", cx));
    pump(&source, &view, cx);
    assert_eq!(with(&view, cx, |state, _| state.row_total()), Count::Exact(100));
    assert_eq!(editor(&view, cx), None);
    assert_eq!(edits_sent(&source), 0);
}
