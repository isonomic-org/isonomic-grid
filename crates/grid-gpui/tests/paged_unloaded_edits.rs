// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Clear, cut, paste, fill and delete over rows of a paged source that
//! are not loaded: the rows are fetched first, then the edit goes to
//! the source as one batch, over the selection it was asked for.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{click, keys, settle, table};
use grid_core::*;
use grid_gpui::{GridEvent, GridState, GridView};
use grid_query::{DelayedSource, MemorySource, PagedConfig};
use ui::{AppContext as _, Entity, Focusable as _, Modifiers, TestAppContext, VisualTestContext};

type Source = DelayedSource<MemorySource>;

const LATENCY: u64 = 40;
const ROWS: usize = 1_000;

fn open_with(
    cx: &mut TestAppContext,
    gather: usize,
) -> (Source, Entity<GridView>, &mut VisualTestContext) {
    let source = DelayedSource::new(MemorySource::new(table(ROWS)), LATENCY);
    let boxed: Box<dyn PagedSource> = Box::new(source.clone());
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let config = PagedConfig {
        block_rows: 100,
        overscan_rows: 100,
        max_gather_rows: gather,
        ..PagedConfig::default()
    };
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

fn open(cx: &mut TestAppContext) -> (Source, Entity<GridView>, &mut VisualTestContext) {
    open_with(cx, 100_000)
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
    for _ in 0..400 {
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
    let into = seen.clone();
    let state = view.read_with(cx, |view, _| view.state().clone());
    cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &GridEvent, _| {
            if let GridEvent::Refused(why) = event {
                into.borrow_mut().push(why.clone());
            }
        })
        .detach()
    });
    seen
}

/// The batches of edits sent to the source, in order.
fn batches(source: &Source) -> Vec<Vec<Edit>> {
    let started = source.started().into_iter();
    started
        .filter_map(|(_, request)| match request {
            SourceRequest::Apply(edits) => Some(edits),
            _ => None,
        })
        .collect()
}

/// The source's value at a row of its table, by column.
fn held(source: &Source, row: usize, column: usize) -> Value {
    source.with(|memory| memory.table().get(row, column))
}

fn not_all_loaded(view: &Entity<GridView>, cx: &mut VisualTestContext) -> bool {
    with(view, cx, |state, _| (0..ROWS).any(|row| !state.is_row_loaded(row)))
}

#[ui::test]
fn clearing_everything_fetches_the_rows_then_sends_one_batch(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx);
    let seen = refusals(&view, cx);
    assert!(not_all_loaded(&view, cx));
    click(&view, cx, 0, 0, Modifiers::default());
    keys(cx, "secondary-a delete");
    // Nothing is sent before the rows are in.
    assert!(batches(&source).is_empty());
    pump(&source, &view, cx);
    let sent = batches(&source);
    assert_eq!(sent.len(), 1, "{:?}", seen.borrow());
    assert_eq!(sent[0].len(), ROWS * 3);
    assert_eq!(held(&source, ROWS - 1, 0), Value::Null);
    // Undo puts every value back, through the source.
    keys(cx, "secondary-z");
    pump(&source, &view, cx);
    assert_eq!(held(&source, ROWS - 1, 0), Value::text("row 000999"), "{:?}", seen.borrow());
}

#[ui::test]
fn paste_fill_and_cut_over_rows_not_loaded_go_ahead(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx);
    click(&view, cx, 0, 1, Modifiers::default());
    // The team column, all of it: one field fills it.
    keys(cx, "ctrl-space");
    with(&view, cx, |state, cx| state.paste_text("ops", cx));
    pump(&source, &view, cx);
    assert_eq!(held(&source, ROWS - 1, 1), Value::text("ops"));
    // Fill down the name column from its first cell.
    click(&view, cx, 0, 0, Modifiers::default());
    keys(cx, "ctrl-space secondary-d");
    pump(&source, &view, cx);
    assert_eq!(held(&source, ROWS - 1, 0), Value::text("row 000000"));
    // Cut the N column: the clipboard has every row, the cells empty.
    click(&view, cx, 0, 2, Modifiers::default());
    keys(cx, "ctrl-space secondary-x");
    pump(&source, &view, cx);
    let text = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(text.unwrap().lines().count(), ROWS);
    assert_eq!(held(&source, ROWS - 1, 2), Value::Null);
    assert_eq!(batches(&source).len(), 3);
}

#[ui::test]
fn deleting_every_row_fetches_them_first(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx);
    click(&view, cx, 0, 0, Modifiers::default());
    keys(cx, "secondary-a");
    // Nothing went yet: the rows are being fetched.
    assert_eq!(with(&view, cx, |state, cx| state.delete_rows(cx)), 0);
    pump(&source, &view, cx);
    assert_eq!(source.with(|memory| memory.table().len()), 0);
    assert_eq!(with(&view, cx, |state, _| state.row_total()), Count::Exact(0));
}

#[ui::test]
fn the_edit_runs_over_the_selection_it_was_asked_for(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx);
    click(&view, cx, 0, 1, Modifiers::default());
    keys(cx, "ctrl-space delete");
    // The user moves on before the rows are in.
    click(&view, cx, 2, 0, Modifiers::default());
    pump(&source, &view, cx);
    assert_eq!(held(&source, ROWS - 1, 1), Value::Null);
    assert_eq!(held(&source, 2, 0), Value::text("row 000002"));
}

#[ui::test]
fn more_rows_than_a_fetch_takes_are_refused_and_a_new_query_drops_the_edit(
    cx: &mut TestAppContext,
) {
    let (source, view, cx) = open_with(cx, 500);
    let seen = refusals(&view, cx);
    click(&view, cx, 0, 0, Modifiers::default());
    keys(cx, "secondary-a delete");
    let why = "cannot clear more than 500 rows at once while some are not loaded";
    assert_eq!(seen.borrow().last().map(String::as_str), Some(why));
    // Within the limit, a sort before the rows are in drops the edit.
    click(&view, cx, 0, 0, Modifiers::default());
    let far = grid_interact::Cell { row: 450, column: 0 };
    with(&view, cx, |state, cx| state.click(far, true, false, cx));
    keys(cx, "delete");
    with(&view, cx, |state, cx| state.sort_by(2, cx));
    pump(&source, &view, cx);
    let last = seen.borrow().last().cloned().unwrap_or_default();
    assert!(last.starts_with("could not clear: "), "{last}");
    assert!(batches(&source).is_empty());
}

#[ui::test]
fn a_column_moved_before_the_rows_are_in_drops_the_edit(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx);
    let seen = refusals(&view, cx);
    click(&view, cx, 0, 1, Modifiers::default());
    keys(cx, "ctrl-space delete");
    with(&view, cx, |state, cx| state.move_column(1, 0, cx));
    pump(&source, &view, cx);
    let why = "could not clear: the columns changed before the rows were in";
    assert_eq!(seen.borrow().last().map(String::as_str), Some(why));
    assert!(batches(&source).is_empty());
    assert_eq!(held(&source, ROWS - 1, 0), Value::text("row 000999"));
}

/// A grid over a source that does not say how many rows it has.
fn open_unknown(
    cx: &mut TestAppContext,
    rows: usize,
) -> (Source, Entity<GridView>, &mut VisualTestContext) {
    let source = DelayedSource::new(MemorySource::new(table(rows)), LATENCY);
    source.hide_count(true);
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let boxed: Box<dyn PagedSource> = Box::new(source.clone());
    let config = PagedConfig { block_rows: 100, overscan_rows: 0, ..PagedConfig::default() };
    let (view, cx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| GridState::paged_with(boxed, config, cx));
        let view = GridView::new(state, cx);
        window.focus(&view.focus_handle(cx), cx);
        view
    });
    settle(cx);
    pump(&source, &view, cx);
    (source, view, cx)
}

/// The rows a batch sets cells of.
fn rows_set(batch: &[Edit]) -> Vec<RowId> {
    let mut rows: Vec<RowId> = batch
        .iter()
        .filter_map(|edit| match edit {
            Edit::SetCell { row, .. } => Some(*row),
            _ => None,
        })
        .collect();
    rows.dedup();
    rows
}

#[ui::test]
fn under_a_count_not_known_the_edit_stops_at_the_last_row(cx: &mut TestAppContext) {
    let (source, view, cx) = open_unknown(cx, 150);
    let seen = refusals(&view, cx);
    click(&view, cx, 0, 0, Modifiers::default());
    keys(cx, "secondary-a delete");
    pump(&source, &view, cx);
    assert_eq!(batches(&source).len(), 1, "{:?}", seen.borrow());
    assert_eq!(held(&source, 149, 0), Value::Null);
    // The end found is the view's end now.
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 150);
}

#[ui::test]
fn a_range_past_the_end_edits_nothing_and_no_row_before_it(cx: &mut TestAppContext) {
    let (source, view, cx) = open_unknown(cx, 150);
    // Row 10, and rows laid out past the end, which are not there.
    let at = |row| grid_interact::Cell { row, column: 0 };
    with(&view, cx, |state, cx| {
        state.click(at(10), false, false, cx);
        state.click(at(180), false, true, cx);
        state.click(at(190), true, false, cx);
    });
    keys(cx, "delete");
    pump(&source, &view, cx);
    let sent = batches(&source);
    assert_eq!(sent.len(), 1);
    assert_eq!(rows_set(&sent[0]), [RowId(11)]);
    assert_eq!(held(&source, 149, 0), Value::text("row 000149"));
}

#[ui::test]
fn rows_all_past_the_end_edit_nothing(cx: &mut TestAppContext) {
    let (source, view, cx) = open_unknown(cx, 100);
    let at = |row| grid_interact::Cell { row, column: 0 };
    with(&view, cx, |state, cx| {
        state.click(at(100), false, false, cx);
        state.click(at(110), true, false, cx);
    });
    keys(cx, "delete");
    pump(&source, &view, cx);
    assert!(batches(&source).is_empty());
    assert_eq!(held(&source, 99, 0), Value::text("row 000099"));
}

#[ui::test]
fn a_fill_past_the_end_stops_at_the_last_row(cx: &mut TestAppContext) {
    let (source, view, cx) = open_unknown(cx, 150);
    let seen = refusals(&view, cx);
    click(&view, cx, 0, 0, Modifiers::default());
    let to = grid_interact::Cell { row: 199, column: 0 };
    with(&view, cx, |state, cx| state.fill_to(to, cx));
    pump(&source, &view, cx);
    let sent = batches(&source);
    assert_eq!(sent.len(), 1, "{:?}", seen.borrow());
    // Rows 2 to 150 by ID: every row there is but the seed.
    assert_eq!(rows_set(&sent[0]), (2..=150).map(RowId).collect::<Vec<_>>());
    assert_eq!(held(&source, 149, 0), Value::text("row 000000"));
}

#[ui::test]
fn after_the_edit_the_selection_is_the_one_it_was_asked_for(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx);
    click(&view, cx, 0, 1, Modifiers::default());
    keys(cx, "ctrl-space");
    let asked = with(&view, cx, |state, _| state.selection().clone());
    keys(cx, "delete");
    click(&view, cx, 2, 0, Modifiers::default());
    pump(&source, &view, cx);
    assert_eq!(with(&view, cx, |state, _| state.selection().clone()), asked);
}

#[ui::test]
fn a_copy_that_finds_the_end_lets_the_selection_and_the_host_know(cx: &mut TestAppContext) {
    let (source, view, cx) = open_unknown(cx, 150);
    let changed = Rc::new(RefCell::new(0));
    let count = changed.clone();
    let state = view.read_with(cx, |view, _| view.state().clone());
    cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &GridEvent, _| {
            if *event == GridEvent::Changed {
                *count.borrow_mut() += 1;
            }
        })
        .detach()
    });
    click(&view, cx, 0, 0, Modifiers::default());
    keys(cx, "secondary-a");
    with(&view, cx, |state, cx| state.copy_cells_with(cx, |_, _| {}));
    let before = *changed.borrow();
    pump(&source, &view, cx);
    assert!(*changed.borrow() > before);
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 150);
    let bottom = with(&view, cx, |state, _| state.selection().ranges[0].rows().1);
    assert!(bottom <= 149, "{bottom}");
}

#[ui::test]
fn a_refused_cell_of_a_row_not_loaded_shows_failed_once_it_loads(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx);
    source.fail_edits(Some("the store is read-only"));
    click(&view, cx, 0, 1, Modifiers::default());
    keys(cx, "ctrl-space delete");
    pump(&source, &view, cx);
    // Scrolled to the end, the last rows load with the value refused,
    // marked failed with the reason, as a loaded cell is.
    with(&view, cx, |state, cx| state.scroll_to(0.0, 1e9, cx));
    pump(&source, &view, cx);
    assert!(with(&view, cx, |state, _| state.is_row_loaded(ROWS - 1)));
    assert_eq!(with(&view, cx, |state, _| state.cell_text(ROWS - 1, 1)), "");
    let why = with(&view, cx, |state, _| state.failure(ROWS - 1, 1));
    assert!(why.as_deref().is_some_and(|why| why.contains("read-only")), "{why:?}");
    // Dismissed, they show what the source holds.
    with(&view, cx, |state, cx| state.dismiss_failures(cx));
    pump(&source, &view, cx);
    assert_eq!(with(&view, cx, |state, _| state.cell_text(ROWS - 1, 1)), "core");
}
