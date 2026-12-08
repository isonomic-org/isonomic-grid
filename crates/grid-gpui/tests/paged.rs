// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A grid over rows that live elsewhere: placeholders until the
//! source answers, the query run by the source, and edits that are
//! pending until it takes them. The source's clock moves only when a
//! test moves it.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{click, keys, settle, table, text};
use grid_core::*;
use grid_gpui::{GridEvent, GridState, GridView};
use grid_interact::{Cell, Mark};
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

/// A grid over `rows` rows behind a source that has not answered yet.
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
    events
        .iter()
        .filter_map(|event| match event {
            GridEvent::Refused(why) => Some(why.clone()),
            _ => None,
        })
        .collect()
}

fn rows_text(view: &Entity<GridView>, cx: &mut VisualTestContext) -> String {
    with(view, cx, |state, _| state.status_text().rows)
}

fn stored(source: &Source, row: usize) -> Value {
    source.with(|source| source.table().get(row, 2))
}

#[ui::test]
fn rows_are_placeholders_until_the_source_answers(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 100_000);
    // Drawn at once, with nothing: the first frame asked and went on.
    assert!(with(&view, cx, |state, _| state.is_paged() && state.is_loading()));
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 0);
    assert_eq!(rows_text(&view, cx), "Loading rows");
    assert_eq!(source.waiting(), 1);
    pump(&source, &view, cx);
    assert_eq!(with(&view, cx, |state, _| state.row_total()), Count::Exact(100_000));
    assert_eq!(rows_text(&view, cx), "100,000 rows");
    assert_eq!(text(&view, cx, 0, 0), "row 000000");
    assert_eq!(
        view.update(cx, |view, cx| view.drawn_text(0, 0, cx)).as_deref(),
        Some("row 000000")
    );
    // The grid holds a few hundred rows of the hundred thousand.
    assert!(with(&view, cx, |state, _| !state.is_row_loaded(50_000) && !state.is_loading()));

    // A jump: placeholders in this frame, rows once the source answers.
    with(&view, cx, |state, cx| state.scroll_to(0.0, 1.0e6, cx));
    let shown = view.read_with(cx, |view, _| view.visible_rows());
    assert!(shown.start > 1_000, "{shown:?}");
    let (loaded, id, blank) = with(&view, cx, |state, _| {
        (
            state.is_row_loaded(shown.start),
            state.row_id(shown.start),
            state.cell_text(shown.start, 0),
        )
    });
    assert_eq!((loaded, id, blank.as_str()), (false, None, ""));
    assert!(source.waiting() > 0);
    pump(&source, &view, cx);
    assert_eq!(text(&view, cx, shown.start, 0), format!("row {:06}", shown.start));
    // Row IDs are the source's own.
    let id = with(&view, cx, |state, _| state.row_id(shown.start));
    assert_eq!(id, source.with(|source| source.table().row_id(shown.start)));
    // The rows left behind were let go of or kept; either way they
    // come back when shown.
    with(&view, cx, |state, cx| state.scroll_to(0.0, 0.0, cx));
    pump(&source, &view, cx);
    assert_eq!(text(&view, cx, 3, 0), "row 000003");
}

#[ui::test]
fn the_source_sorts_filters_and_searches(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 5_000);
    pump(&source, &view, cx);
    // A header click: the source sorts, and the count stands meanwhile.
    with(&view, cx, |state, cx| state.sort_by(2, cx));
    assert_eq!(
        with(&view, cx, |state, _| (state.row_count(), state.is_row_loaded(0))),
        (5_000, false)
    );
    pump(&source, &view, cx);
    assert_eq!((text(&view, cx, 0, 2), text(&view, cx, 0, 0)), ("1".into(), "row 004999".into()));
    let sorted = source.started().iter().any(|(_, request)| {
        matches!(request, SourceRequest::Fetch(fetch) if fetch.query.sort.len() == 1)
    });
    assert!(sorted, "the sort travelled in the fetch");
    // A column's condition and a search narrow the rows there too.
    let team = Condition::Equals(Value::text("apps"));
    with(&view, cx, |state, cx| state.set_column_filter(&ColumnId::new("team"), Some(team), cx));
    pump(&source, &view, cx);
    assert_eq!(rows_text(&view, cx), "1,667 rows");
    assert_eq!(text(&view, cx, 0, 1), "apps");
    with(&view, cx, |state, cx| state.set_search("ROW 00012", cx));
    pump(&source, &view, cx);
    assert_eq!(rows_text(&view, cx), "3 rows");
    // Grouping is not asked of a paged source: refused, view kept.
    let seen = events(&view, cx);
    with(&view, cx, |state, cx| state.group_by(vec![ColumnId::new("team")], cx));
    assert_eq!(refusals(&seen), ["the source does not support grouping on a paged source"]);
    assert!(with(&view, cx, |state, _| state.query().group_by.is_empty()));
}

#[ui::test]
fn an_unknown_count_grows_until_the_end_is_found(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 250);
    source.hide_count(true);
    pump(&source, &view, cx);
    assert_eq!(with(&view, cx, |state, _| state.row_total()), Count::AtLeast(200));
    assert_eq!(rows_text(&view, cx), "200+ rows");
    with(&view, cx, |state, cx| state.scroll_to(0.0, 1.0e6, cx));
    pump(&source, &view, cx);
    with(&view, cx, |state, cx| state.scroll_to(0.0, 1.0e6, cx));
    pump(&source, &view, cx);
    assert_eq!(rows_text(&view, cx), "250 rows");
    assert_eq!(view.read_with(cx, |view, _| view.visible_rows()).end, 250);
}

#[ui::test]
fn a_large_lower_bound_is_grouped(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 5_000);
    source.hide_count(true);
    pump(&source, &view, cx);
    // Scrolling down a little at a time grows the count a block at a time.
    let (mut total, mut y) = (with(&view, cx, |state, _| state.row_total()), 0.0);
    for step in 0.. {
        if !matches!(total, Count::AtLeast(n) if n < 1_000) {
            break;
        }
        assert!(step < 200, "the count stopped growing at {total:?}");
        y += 1_000.0;
        with(&view, cx, |state, cx| state.scroll_to(0.0, y, cx));
        pump(&source, &view, cx);
        total = with(&view, cx, |state, _| state.row_total());
    }
    let Count::AtLeast(n) = total else { panic!("the end was found early: {total:?}") };
    assert_eq!(rows_text(&view, cx), format!("{},{:03}+ rows", n / 1_000, n % 1_000));
}

#[ui::test]
fn an_edit_is_pending_until_the_source_takes_it_and_undo_goes_the_same_way(
    cx: &mut TestAppContext,
) {
    let (source, view, cx) = open(cx, 1_000);
    pump(&source, &view, cx);
    // Typed in the cell, as a person does.
    click(&view, cx, 2, 2, Modifiers::default());
    keys(cx, "7 7 enter");
    let mark = |cx: &mut VisualTestContext| {
        with(&view, cx, |state, _| state.cell_mark(2, 2).map(|mark| mark == Mark::Pending))
    };
    // Shown at once and marked; the source does not have it yet.
    assert_eq!((text(&view, cx, 2, 2), mark(cx)), ("77".into(), Some(true)));
    assert_eq!(stored(&source, 2), Value::Int(998));
    pump(&source, &view, cx);
    assert_eq!((text(&view, cx, 2, 2), mark(cx)), ("77".into(), None));
    assert_eq!(stored(&source, 2), Value::Int(77));
    // The host saves nothing itself: the edit went to the source.
    assert!(with(&view, cx, |state, _| state.take_changes()).is_empty());
    // Undo sends the inverse through the same source.
    with(&view, cx, |state, cx| state.undo(cx));
    assert_eq!((text(&view, cx, 2, 2), mark(cx)), ("998".into(), Some(true)));
    pump(&source, &view, cx);
    assert_eq!(stored(&source, 2), Value::Int(998));
    with(&view, cx, |state, cx| state.redo(cx));
    pump(&source, &view, cx);
    assert_eq!(stored(&source, 2), Value::Int(77));
}

#[ui::test]
fn a_refused_batch_goes_back_whole_and_says_why(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 1_000);
    pump(&source, &view, cx);
    let seen = events(&view, cx);
    source.fail_edits(Some("the table is locked"));
    // One paste over two cells is one batch.
    with(&view, cx, |state, cx| {
        state.click(Cell { row: 0, column: 2 }, false, false, cx);
        state.paste_text("5\n6", cx);
    });
    assert_eq!((text(&view, cx, 0, 2), text(&view, cx, 1, 2)), ("5".into(), "6".into()));
    pump(&source, &view, cx);
    assert_eq!((text(&view, cx, 0, 2), text(&view, cx, 1, 2)), ("1000".into(), "999".into()));
    assert_eq!(refusals(&seen), ["not saved: the source failed: the table is locked"]);
    assert_eq!((stored(&source, 0), stored(&source, 1)), (Value::Int(1_000), Value::Int(999)));
    // No mark stays, and there is nothing to undo.
    let (mark, undo) =
        with(&view, cx, |state, _| (state.cell_mark(0, 2).is_some(), state.can_undo()));
    assert_eq!((mark, undo), (false, false));
    // A rule is checked before anything is sent.
    let sent = source.started().len();
    let wrong = with(&view, cx, |state, cx| state.set_cell_text(0, 2, "not a number", cx));
    assert!(wrong.is_err());
    assert_eq!(source.started().len(), sent);
}

#[ui::test]
fn rows_are_added_and_deleted_by_the_source(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 300);
    pump(&source, &view, cx);
    with(&view, cx, |state, cx| {
        state.click(Cell { row: 1, column: 0 }, false, false, cx);
        state.click(Cell { row: 2, column: 0 }, true, false, cx);
    });
    assert_eq!(with(&view, cx, |state, cx| state.delete_rows(cx)), 2);
    // Still shown until the source confirms.
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 300);
    pump(&source, &view, cx);
    assert_eq!(rows_text(&view, cx), "298 rows");
    assert_eq!(text(&view, cx, 1, 0), "row 000003");
    with(&view, cx, |state, cx| state.insert_row(false, cx));
    pump(&source, &view, cx);
    assert_eq!(rows_text(&view, cx), "299 rows");
    assert_eq!(
        (text(&view, cx, 1, 0), text(&view, cx, 2, 0)),
        (String::new(), "row 000003".into())
    );
    assert_eq!(source.with(|source| source.table().len()), 299);
}

#[ui::test]
fn changes_from_elsewhere_arrive_through_the_source_and_flash(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 300);
    pump(&source, &view, cx);
    let row = with(&view, cx, |state, _| state.row_id(4)).unwrap();
    let edit = Edit::SetCell { row, column: ColumnId::new("n"), value: Value::Int(-4) };
    source.with(|source| source.apply(&[edit]).unwrap());
    with(&view, cx, |state, cx| state.poll_source(1_000, cx));
    assert_eq!(text(&view, cx, 4, 2), "-4");
    let flashing = |cx: &mut VisualTestContext| {
        with(&view, cx, |state, _| state.cell_mark(4, 2).map(|mark| mark == Mark::Flash))
    };
    assert_eq!(flashing(cx), Some(true));
    with(&view, cx, |state, cx| state.tick(5_000, cx));
    assert_eq!(flashing(cx), None);
}

#[ui::test]
fn a_source_that_fails_is_reported_once_and_tried_again(cx: &mut TestAppContext) {
    let source = DelayedSource::new(MemorySource::new(table(500)), LATENCY);
    source.fail_fetches(Some("offline"));
    let (view, cx) = open_source(cx, Box::new(source.clone()));
    let seen = events(&view, cx);
    pump(&source, &view, cx);
    // Later tries fail too, and say nothing more.
    for _ in 0..3 {
        source.advance(5_000);
        let now = source.now();
        with(&view, cx, |state, cx| state.poll_source(now, cx));
        pump(&source, &view, cx);
    }
    assert_eq!(refusals(&seen), ["could not load rows: the source failed: offline"]);
    assert!(source.started().len() > 1, "it was tried again");
    source.fail_fetches(None);
    source.advance(5_000);
    let now = source.now();
    with(&view, cx, |state, cx| state.poll_source(now, cx));
    pump(&source, &view, cx);
    assert_eq!(text(&view, cx, 0, 0), "row 000000");
}

#[ui::test]
fn the_selection_finds_its_row_again_when_a_sort_brings_it_back(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 150);
    pump(&source, &view, cx);
    click(&view, cx, 3, 0, Modifiers::default());
    let id = with(&view, cx, |state, _| state.row_id(3));
    // N runs against the rows' own order, so sorting by it turns
    // them around.
    with(&view, cx, |state, cx| state.sort_by(2, cx));
    assert_eq!(common::active(&view, cx).row, 3, "kept in place while nothing is loaded");
    pump(&source, &view, cx);
    let row = common::active(&view, cx).row;
    assert_eq!((row, with(&view, cx, |state, _| state.row_id(row))), (146, id));
}

#[ui::test]
fn undo_never_reaches_past_a_row_change(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 300);
    pump(&source, &view, cx);
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "5", cx)).unwrap();
    pump(&source, &view, cx);
    assert!(with(&view, cx, |state, _| state.can_undo()));
    with(&view, cx, |state, cx| {
        state.click(Cell { row: 4, column: 0 }, false, false, cx);
        state.delete_rows(cx)
    });
    pump(&source, &view, cx);
    // The delete is the source's; undo does not take back the older
    // edit in its place.
    assert!(!with(&view, cx, |state, _| state.can_undo()));
    assert_eq!((text(&view, cx, 0, 2), stored(&source, 0)), ("5".into(), Value::Int(5)));
}

#[ui::test]
fn pinned_rows_load_wherever_the_view_is_scrolled(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 50_000);
    pump(&source, &view, cx);
    with(&view, cx, |state, cx| {
        state.pin_rows(1, 1, cx);
        state.scroll_to(0.0, 400_000.0, cx);
    });
    pump(&source, &view, cx);
    assert!(view.read_with(cx, |view, _| view.visible_rows()).start > 1_000);
    assert_eq!(text(&view, cx, 0, 0), "row 000000");
    assert_eq!(text(&view, cx, 49_999, 0), "row 049999");
}

/// A source that cannot sort.
struct Unsorted(Source);

impl PagedSource for Unsorted {
    fn schema(&self) -> &[ColumnSpec] {
        self.0.schema()
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities { sort: false, ..self.0.capabilities() }
    }
    fn start(&mut self, id: RequestId, request: SourceRequest) {
        self.0.start(id, request);
    }
    fn poll(&mut self) -> Vec<(RequestId, SourceReply)> {
        self.0.poll()
    }
}

#[ui::test]
fn a_stage_the_source_cannot_run_is_refused_and_the_view_kept(cx: &mut TestAppContext) {
    let source = DelayedSource::new(MemorySource::new(table(300)), LATENCY);
    let (view, cx) = open_source(cx, Box::new(Unsorted(source.clone())));
    pump(&source, &view, cx);
    let seen = events(&view, cx);
    with(&view, cx, |state, cx| state.sort_by(2, cx));
    assert_eq!(refusals(&seen), ["the source does not support sorting"]);
    assert!(with(&view, cx, |state, _| state.query().sort.is_empty()));
    assert_eq!((source.waiting(), text(&view, cx, 0, 0)), (0, "row 000000".into()));
}

#[ui::test]
fn a_row_is_not_added_next_to_a_row_not_loaded_yet(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 1_000);
    pump(&source, &view, cx);
    let first_missing =
        with(&view, cx, |state, _| (0..1_000).find(|row| !state.is_row_loaded(*row)).unwrap());
    let seen = events(&view, cx);
    let sent = source.started().len();
    // Below the last row loaded, the row after it is a placeholder.
    with(&view, cx, |state, cx| {
        state.click(Cell { row: first_missing - 1, column: 0 }, false, false, cx);
    });
    let unloaded = with(&view, cx, |state, _| state.row_id(first_missing).is_none());
    assert!(unloaded);
    let inserted = with(&view, cx, |state, cx| state.insert_row(true, cx));
    // Above a placeholder, the same.
    with(&view, cx, |state, cx| {
        state.click(Cell { row: first_missing, column: 0 }, false, false, cx);
    });
    with(&view, cx, |state, cx| state.insert_row(false, cx));
    assert_eq!(inserted, None);
    let why = "the row to add next to is not loaded yet".to_owned();
    assert_eq!(refusals(&seen), [why.clone(), why]);
    let edits = source.started().into_iter().skip(sent);
    assert!(edits.filter(|(_, request)| matches!(request, SourceRequest::Apply(_))).count() == 0);
    // Above a row that is loaded, the row goes where it was asked to.
    with(&view, cx, |state, cx| {
        state.click(Cell { row: first_missing - 1, column: 0 }, false, false, cx);
    });
    with(&view, cx, |state, cx| state.insert_row(false, cx));
    pump(&source, &view, cx);
    assert_eq!(refusals(&seen).len(), 2);
    assert_eq!(source.with(|source| source.table().len()), 1_001);
    let at = source.with(|source| source.table().get(first_missing - 1, 0));
    assert_eq!(at, Value::Null);
}
