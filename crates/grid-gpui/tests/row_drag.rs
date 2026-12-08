// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dragging rows by their handle in a headless window: a line shows
//! where they would go, letting go moves them as one step of undo,
//! Escape lets go of them, and a move with no meaning is refused.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{active, click, keys, next_frames, open, open_table, settle, table, text};
use grid_core::{ColumnId, Direction, SortKey, SourceRequest, Table, Value, ViewQuery};
use grid_gpui::{GridEvent, GridState, GridView};
use grid_query::{DelayedSource, MemorySource, PagedConfig};
use ui::{
    AppContext as _, Entity, Focusable as _, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Pixels, Point, TestAppContext, VisualTestContext, point, px,
};

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    settle(cx);
    out
}

fn names(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<String> {
    let rows = with(view, cx, |state, _| state.row_count());
    (0..rows).map(|row| text(view, cx, row, 0)).collect()
}

/// The rows of a ten-row table, by number, as named.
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

fn handle(cx: &mut VisualTestContext) -> Option<Point<Pixels>> {
    cx.debug_bounds("row-handle").map(|bounds| bounds.center())
}

fn press(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_event(MouseDownEvent {
        position: at,
        button: MouseButton::Left,
        click_count: 1,
        ..Default::default()
    });
    settle(cx);
}

fn move_to(cx: &mut VisualTestContext, to: Point<Pixels>) {
    cx.simulate_event(MouseMoveEvent {
        position: to,
        pressed_button: Some(MouseButton::Left),
        ..Default::default()
    });
    settle(cx);
}

fn release(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_event(MouseUpEvent {
        position: at,
        button: MouseButton::Left,
        ..Default::default()
    });
    settle(cx);
}

/// A point in the lower half of a row: the gap below it.
fn below(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize) -> Point<Pixels> {
    let cell = view.read_with(cx, |view, _| view.cell_bounds(row, 1)).unwrap();
    point(cell.center().x, cell.bottom() - cell.size.height / 4.)
}

/// A point in the upper half of a row: the gap above it.
fn above(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize) -> Point<Pixels> {
    let cell = view.read_with(cx, |view, _| view.cell_bounds(row, 1)).unwrap();
    point(cell.center().x, cell.origin.y + cell.size.height / 4.)
}

fn line_y(cx: &mut VisualTestContext) -> Option<Pixels> {
    cx.debug_bounds("row-drop").map(|bounds| bounds.center().y)
}

#[ui::test]
fn dragging_the_handle_moves_the_selected_rows_as_one_step(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 10);
    click(&view, cx, 1, 1, Modifiers::none());
    click(&view, cx, 2, 1, Modifiers::shift());
    let moved = with(&view, cx, |state, _| state.row_id(1)).unwrap();
    let from = handle(cx).expect("the handle is drawn beside the active row");
    let row = view.read_with(cx, |view, _| view.cell_bounds(1, 0)).unwrap();
    assert!(from.y > row.origin.y && from.y < row.bottom(), "beside the active row");
    assert!(from.x < row.origin.x + px(4.), "on the cells' left edge");
    press(cx, from);
    assert!(line_y(cx).is_none(), "no line before the pointer moves");
    let at = below(&view, cx, 6);
    move_to(cx, at);
    let gap = view.read_with(cx, |view, _| view.cell_bounds(7, 1)).unwrap().origin.y;
    let y = line_y(cx).expect("a line shows where the rows would go");
    assert!((y - gap).abs() < px(2.), "the line {y:?} is between rows 6 and 7 at {gap:?}");
    // Over the rows held, or just after them, they would stay put.
    let at = above(&view, cx, 2);
    move_to(cx, at);
    assert!(line_y(cx).is_none(), "inside the rows held, no line");
    let at = above(&view, cx, 3);
    move_to(cx, at);
    assert!(line_y(cx).is_none(), "just after the rows held, no line");
    let at = below(&view, cx, 6);
    move_to(cx, at);
    assert_eq!(names(&view, cx), rows(&(0..10).collect::<Vec<_>>()), "nothing moves while held");
    let at = below(&view, cx, 6);
    release(cx, at);
    assert!(line_y(cx).is_none());
    assert_eq!(names(&view, cx), rows(&[0, 3, 4, 5, 6, 1, 2, 7, 8, 9]));
    let at = active(&view, cx).row;
    let now = with(&view, cx, |state, _| state.row_id(at));
    assert_eq!(now, Some(moved), "the selection moved with its rows, by ID");
    let range =
        view.read_with(cx, |view, cx| *view.state().read(cx).selection().ranges.last().unwrap());
    assert_eq!(range.rows(), (5, 6));
    keys(cx, "secondary-z");
    assert_eq!(names(&view, cx), rows(&(0..10).collect::<Vec<_>>()), "one undo puts them back");
    assert!(!with(&view, cx, |state, _| state.can_undo()));
}

#[ui::test]
fn rows_go_to_the_top_and_the_end(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 4);
    click(&view, cx, 2, 1, Modifiers::none());
    let from = handle(cx).unwrap();
    press(cx, from);
    let at = above(&view, cx, 0);
    move_to(cx, at);
    let at = above(&view, cx, 0);
    release(cx, at);
    assert_eq!(names(&view, cx), rows(&[2, 0, 1, 3]));
    assert_eq!(active(&view, cx).row, 0);
    // Below every row, past the cells, is the end.
    let from = handle(cx).unwrap();
    press(cx, from);
    let grid = view.read_with(cx, |view, _| view.bounds());
    let past = point(grid.center().x, grid.bottom() - px(2.));
    move_to(cx, past);
    let last = view.read_with(cx, |view, _| view.cell_bounds(3, 1)).unwrap().bottom();
    assert!((line_y(cx).unwrap() - last).abs() < px(2.), "the line is under the last row");
    release(cx, past);
    assert_eq!(names(&view, cx), rows(&[0, 1, 3, 2]));
}

#[ui::test]
fn escape_lets_go_without_moving(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 10);
    click(&view, cx, 1, 1, Modifiers::none());
    let from = handle(cx).unwrap();
    press(cx, from);
    let at = below(&view, cx, 5);
    move_to(cx, at);
    assert!(line_y(cx).is_some());
    keys(cx, "escape");
    assert!(line_y(cx).is_none(), "the line goes with the drag");
    let at = below(&view, cx, 6);
    move_to(cx, at);
    assert!(line_y(cx).is_none(), "moving on does not take the rows up again");
    let at = below(&view, cx, 6);
    release(cx, at);
    assert_eq!(names(&view, cx), rows(&(0..10).collect::<Vec<_>>()));
    assert!(!with(&view, cx, |state, _| state.can_undo()));
    assert_eq!(active(&view, cx).row, 1, "the selection stays");
    assert!(handle(cx).is_some(), "the handle is offered again");
}

#[ui::test]
fn the_handle_hides_while_a_cell_is_edited(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 10);
    click(&view, cx, 2, 1, Modifiers::none());
    assert!(handle(cx).is_some());
    keys(cx, "enter");
    assert!(handle(cx).is_none());
    keys(cx, "escape");
    assert!(handle(cx).is_some());
}

#[ui::test]
fn held_past_the_bottom_the_grid_scrolls_and_the_rows_go_far(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 200);
    click(&view, cx, 0, 1, Modifiers::none());
    let from = handle(cx).unwrap();
    press(cx, from);
    let grid = view.read_with(cx, |view, _| view.bounds());
    let out = point(grid.center().x, grid.bottom() + px(40.));
    move_to(cx, out);
    for _ in 0..5 {
        next_frames(cx);
    }
    let first = view.read_with(cx, |view, _| view.visible_rows().start);
    assert!(first > 0, "the grid scrolled down while the rows were held");
    assert!(line_y(cx).is_some(), "the line is on the last row drawn");
    release(cx, out);
    let names = names(&view, cx);
    let at = names.iter().position(|name| name == "row 000000").unwrap();
    assert!(at > first, "row 0 went to {at}, past the first row then drawn, {first}");
    keys(cx, "secondary-z");
    assert_eq!(text(&view, cx, 0, 0), "row 000000");
}

#[ui::test]
fn a_sorted_or_grouped_view_refuses(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 10);
    let refused = refusals(&view, cx);
    let sorted = ViewQuery {
        sort: vec![SortKey { column: ColumnId::new("n"), direction: Direction::Ascending }],
        ..ViewQuery::default()
    };
    let grouped = ViewQuery { group_by: vec![ColumnId::new("team")], ..ViewQuery::default() };
    for query in [sorted, grouped] {
        with(&view, cx, |state, cx| state.set_query(query, cx));
        click(&view, cx, 1, 1, Modifiers::none());
        let before = names(&view, cx);
        let from = handle(cx).expect("the handle is offered, and says why it cannot move");
        press(cx, from);
        let at = below(&view, cx, 5);
        move_to(cx, at);
        assert!(line_y(cx).is_none());
        let at = below(&view, cx, 5);
        release(cx, at);
        assert_eq!(names(&view, cx), before);
    }
    let why = "rows can be moved only while the view is not sorted or grouped".to_owned();
    assert_eq!(*refused.borrow(), [why.clone(), why]);
}

#[ui::test]
fn a_read_only_table_refuses(cx: &mut TestAppContext) {
    let plain = table(5);
    let specs = plain.specs().iter().cloned().map(|spec| spec.read_only(true)).collect();
    let mut locked = Table::new(specs);
    for row in 0..plain.len() {
        let values: Vec<_> = (0..3).map(|column| plain.get(row, column)).collect();
        locked.push(&values).unwrap();
    }
    let (view, cx) = open_table(cx, locked);
    let refused = refusals(&view, cx);
    click(&view, cx, 1, 1, Modifiers::none());
    let from = handle(cx).unwrap();
    press(cx, from);
    let at = below(&view, cx, 3);
    move_to(cx, at);
    let at = below(&view, cx, 3);
    release(cx, at);
    keys(cx, "secondary-alt-down");
    with(&view, cx, |state, cx| state.move_rows(4, cx));
    assert_eq!(names(&view, cx), rows(&[0, 1, 2, 3, 4]));
    assert_eq!(*refused.borrow(), vec!["the table is read-only".to_owned(); 3]);
}

#[ui::test]
fn the_keys_move_rows_and_skip_a_move_to_nowhere(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 5);
    click(&view, cx, 1, 1, Modifiers::none());
    keys(cx, "secondary-alt-down");
    assert_eq!(names(&view, cx), rows(&[0, 2, 1, 3, 4]));
    keys(cx, "secondary-z");
    // A move to where the rows already are is no step of undo.
    with(&view, cx, |state, cx| state.move_rows(2, cx));
    assert!(!with(&view, cx, |state, _| state.can_undo()));
    assert_eq!(names(&view, cx), rows(&[0, 1, 2, 3, 4]));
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

/// Drags the active row to `at` and lets go there; gives where the
/// line was drawn and the rows' names after, then undoes the move.
fn drop_at(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    at: Point<Pixels>,
) -> (Pixels, Vec<String>) {
    let from = handle(cx).expect("the handle is drawn");
    press(cx, from);
    move_to(cx, at);
    let y = line_y(cx).expect("a line is drawn");
    release(cx, at);
    let names = names(view, cx);
    keys(cx, "secondary-z");
    (y, names)
}

/// Scrolls so that `row` is the first row of the scrolling band.
fn scroll_to_row(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize) {
    let height = view.read_with(cx, |view, _| view.cell_bounds(0, 1)).unwrap().size.height;
    view.update(cx, |view, cx| {
        let y = f64::from(f32::from(height)) * row as f64;
        view.state().update(cx, |state, cx| state.scroll_to(0.0, y, cx));
    });
    next_frames(cx);
}

#[ui::test]
fn beside_rows_pinned_at_the_top_one_line_is_one_place(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 200);
    with(&view, cx, |state, cx| state.pin_rows(2, 0, cx));
    // Not scrolled, the band meets row 2: below pinned row 1 is above
    // row 2, as drawn.
    click(&view, cx, 0, 1, Modifiers::none());
    let edge = view.read_with(cx, |view, _| view.cell_bounds(1, 1)).unwrap().bottom();
    let at = below(&view, cx, 1);
    let (y, names) = drop_at(&view, cx, at);
    assert!((y - edge).abs() < px(2.), "the line {y:?} is on the band's edge {edge:?}");
    assert_eq!(names[..4], rows(&[1, 0, 2, 3])[..]);

    // Scrolled, row 2 is out of sight under the band: below pinned row
    // 1 and above the first row drawn are one line and one place.
    scroll_to_row(&view, cx, 54);
    let first = view.read_with(cx, |view, _| view.visible_rows().start);
    assert!(first > 2, "row 2 is out of sight");
    click(&view, cx, 0, 1, Modifiers::none());
    let edge = view.read_with(cx, |view, _| view.cell_bounds(first, 1)).unwrap().origin.y;
    let at = below(&view, cx, 1);
    let lower_band = drop_at(&view, cx, at);
    let at = above(&view, cx, first);
    let upper_row = drop_at(&view, cx, at);
    for (y, names) in [&lower_band, &upper_row] {
        assert!((*y - edge).abs() < px(2.), "the line {y:?} is on the band's edge {edge:?}");
        assert_eq!(names[first - 1], "row 000000", "the row lands just above row {first}");
        assert_eq!(names[first], format!("row {first:06}"));
        assert_eq!(names[..2], rows(&[1, 2])[..]);
    }
    assert_eq!(lower_band, upper_row);
}

#[ui::test]
fn beside_rows_pinned_at_the_bottom_one_line_is_one_place(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 200);
    with(&view, cx, |state, cx| state.pin_rows(0, 2, cx));
    scroll_to_row(&view, cx, 54);
    let last = view.read_with(cx, |view, _| view.visible_rows().end) - 1;
    assert!(last < 197, "row 197 is out of sight");
    click(&view, cx, 60, 1, Modifiers::none());
    let edge = view.read_with(cx, |view, _| view.cell_bounds(198, 1)).unwrap().origin.y;
    let at = below(&view, cx, last);
    let lower_row = drop_at(&view, cx, at);
    let at = above(&view, cx, 198);
    let upper_band = drop_at(&view, cx, at);
    for (y, names) in [&lower_row, &upper_band] {
        assert!((*y - edge).abs() < px(2.), "the line {y:?} is on the band's edge {edge:?}");
        assert_eq!(names[last], "row 000060", "the row lands just below row {last}");
        assert_eq!(names[last - 1], format!("row {last:06}"));
        assert_eq!(names[198..], rows(&[198, 199])[..]);
    }
    assert_eq!(lower_row, upper_band);
}

#[ui::test]
fn beside_rows_pinned_at_the_bottom_that_meet_the_rows_drawn(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    with(&view, cx, |state, cx| state.pin_rows(0, 2, cx));
    next_frames(cx);
    click(&view, cx, 0, 1, Modifiers::none());
    let edge = view.read_with(cx, |view, _| view.cell_bounds(4, 1)).unwrap().origin.y;
    let at = above(&view, cx, 4);
    let (y, names) = drop_at(&view, cx, at);
    assert!((y - edge).abs() < px(2.), "the line {y:?} is on the band's edge {edge:?}");
    assert_eq!(names, rows(&[1, 2, 3, 0, 4, 5]));
}

#[ui::test]
fn rows_that_change_while_held_do_not_send_the_rows_to_an_old_place(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 10);
    // Rows 1, 4 and 7 are on the team "apps".
    click(&view, cx, 7, 1, Modifiers::none());
    let from = handle(cx).unwrap();
    press(cx, from);
    let at = below(&view, cx, 3);
    move_to(cx, at);
    assert!(line_y(cx).is_some(), "between rows 3 and 4");
    // Now only three rows show; the pointer is past the last, just
    // after the held row, so letting go moves nothing. The place
    // noted at the last move, before view row 4, is the end now.
    with(&view, cx, |state, cx| state.set_search("apps", cx));
    assert_eq!(names(&view, cx), rows(&[1, 4, 7]));
    release(cx, at);
    assert_eq!(names(&view, cx), rows(&[1, 4, 7]));
    with(&view, cx, |state, cx| state.set_search("", cx));
    assert_eq!(names(&view, cx), rows(&(0..10).collect::<Vec<_>>()));
    assert!(!with(&view, cx, |state, _| state.can_undo()));
}
