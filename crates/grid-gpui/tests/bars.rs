// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The status bar, the search bar and the find bar on a grid in a
//! headless window.

extern crate ui as gpui;

mod common;

use common::{active, click, keys, open, open_table, settle};
use grid_core::{ColumnId, ColumnSpec, ColumnType, Condition, Table, Value};
use grid_gpui::{GridState, GridView, StatusText};
use grid_interact::Cell;
use ui::{Bounds, Entity, Modifiers, Pixels, TestAppContext, VisualTestContext};

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    view.update(cx, |view, cx| view.state().update(cx, f))
}

fn status(view: &Entity<GridView>, cx: &mut VisualTestContext) -> StatusText {
    view.update(cx, |view, cx| view.status_text(cx))
}

fn figures(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<String> {
    status(view, cx).figures.into_iter().map(|(name, value)| format!("{name} {value}")).collect()
}

fn shift() -> Modifiers {
    Modifiers { shift: true, ..Default::default() }
}

fn label(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |view, _| view.find_label())
}

fn at(row: usize, column: usize) -> Cell {
    Cell { row, column }
}

#[ui::test]
fn the_status_bar_counts_rows_and_selected_cells(cx: &mut TestAppContext) {
    // Twelve rows: teams core, apps, infra in turn; n from 12 down to 1.
    let (view, cx) = open(cx, 12);
    let shown = status(&view, cx);
    assert_eq!((shown.rows.as_str(), shown.filter, shown.figures.len()), ("12 rows", None, 0));

    // Four numbers in one column.
    click(&view, cx, 0, 2, Modifiers::default());
    click(&view, cx, 3, 2, shift());
    assert_eq!(figures(&view, cx), ["Count 4", "Sum 42", "Average 10.5", "Min 9", "Max 12"]);
    // Text and numbers: every value counts, the figures are over the
    // numbers.
    click(&view, cx, 0, 0, Modifiers::default());
    click(&view, cx, 1, 2, shift());
    assert_eq!(figures(&view, cx), ["Count 6", "Sum 23", "Average 11.5", "Min 11", "Max 12"]);
    // Text alone has a count and no figures.
    click(&view, cx, 0, 1, Modifiers::default());
    click(&view, cx, 2, 1, shift());
    assert_eq!(figures(&view, cx), ["Count 3"]);

    // A filter narrows the rows and is named.
    with(&view, cx, |state, cx| {
        state.set_column_filter(
            &ColumnId::new("team"),
            Some(Condition::Equals(Value::text("core"))),
            cx,
        )
    });
    settle(cx);
    let text = status(&view, cx);
    assert_eq!(text.rows, "4 of 12 rows");
    assert_eq!(text.filter.as_deref(), Some("Filtered by Team"));
    with(&view, cx, |state, cx| {
        state.set_column_filter(&ColumnId::new("n"), Some(Condition::Greater(Value::Int(100))), cx)
    });
    let text = status(&view, cx);
    assert_eq!(text.rows, "0 of 12 rows");
    assert_eq!(text.filter.as_deref(), Some("Filtered by Team, N"));
    // A search narrows the rows too, and names no column.
    with(&view, cx, |state, cx| state.clear_filters(cx));
    with(&view, cx, |state, cx| state.set_search("infra", cx));
    let shown = status(&view, cx);
    assert_eq!((shown.rows.as_str(), shown.filter, shown.figures.len()), ("4 of 12 rows", None, 0));
}

#[ui::test]
fn the_status_bar_totals_durations_as_durations(cx: &mut TestAppContext) {
    let mut table = Table::new(vec![
        ColumnSpec::new("t", "Took", ColumnType::Duration),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    for (seconds, n) in [(1, 10), (2, 20)] {
        table.push(&[Value::Duration(seconds * 1_000_000), Value::Int(n)]).unwrap();
    }
    let (view, cx) = open_table(cx, table);
    // A duration column's figures are durations, on a clock as its
    // cells show them, the sum and average as well as the extremes.
    click(&view, cx, 0, 0, Modifiers::default());
    click(&view, cx, 1, 0, shift());
    assert_eq!(
        figures(&view, cx),
        ["Count 2", "Sum 0:00:03", "Average 0:00:01.5", "Min 0:00:01", "Max 0:00:02"]
    );
    // Durations with plain numbers neither add nor compare: the count
    // alone shows.
    click(&view, cx, 1, 1, shift());
    assert_eq!(figures(&view, cx), ["Count 4"]);
    // The plain numbers alone are totalled as before.
    click(&view, cx, 0, 1, Modifiers::default());
    click(&view, cx, 1, 1, shift());
    assert_eq!(figures(&view, cx), ["Count 2", "Sum 30", "Average 15", "Min 10", "Max 20"]);
}

#[ui::test]
fn the_status_bar_groups_large_counts(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12_345);
    assert_eq!(status(&view, cx).rows, "12,345 rows");
    // One row in three is on the infra team.
    with(&view, cx, |state, cx| state.set_search("infra", cx));
    assert_eq!(status(&view, cx).rows, "4,115 of 12,345 rows");
    // The selection's count too: every cell of the rows found.
    with(&view, cx, |state, cx| state.select_all(cx));
    assert_eq!(figures(&view, cx)[0], "Count 12,345");
}

#[ui::test]
fn the_status_bar_follows_edits(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    click(&view, cx, 0, 2, Modifiers::default());
    click(&view, cx, 2, 2, shift());
    assert_eq!(figures(&view, cx)[1], "Sum 6");
    // Asked again with nothing changed, it says the same.
    assert_eq!(figures(&view, cx)[1], "Sum 6");
    // An edit changes the figures though the rows and selection stay.
    click(&view, cx, 0, 2, Modifiers::default());
    keys(cx, "f2");
    keys(cx, "backspace 9 enter");
    click(&view, cx, 0, 2, Modifiers::default());
    click(&view, cx, 2, 2, shift());
    assert_eq!(figures(&view, cx)[1], "Sum 12");
    keys(cx, "secondary-z");
    assert_eq!(figures(&view, cx)[1], "Sum 6");
}

#[ui::test]
fn the_find_bar_steps_through_matches(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    keys(cx, "secondary-shift-f");
    cx.simulate_input("INFRA");
    settle(cx);
    // Typing counts the matches and moves nothing, hides no row.
    assert_eq!(label(&view, cx).as_deref(), Some("4 matches"));
    assert_eq!(active(&view, cx), at(0, 0));
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 12);

    keys(cx, "enter");
    assert_eq!((active(&view, cx), label(&view, cx)), (at(2, 1), Some("1 of 4".into())));
    keys(cx, "enter");
    assert_eq!((active(&view, cx), label(&view, cx)), (at(5, 1), Some("2 of 4".into())));
    keys(cx, "shift-enter");
    assert_eq!(active(&view, cx), at(2, 1));
    // Back past the first, it wraps to the last.
    keys(cx, "shift-enter");
    assert_eq!((active(&view, cx), label(&view, cx)), (at(11, 1), Some("4 of 4".into())));

    // Escape closes the bar; the cells have the keys, and F3 goes on
    // finding the same text.
    keys(cx, "escape");
    assert_eq!(label(&view, cx), None);
    keys(cx, "up");
    assert_eq!(active(&view, cx), at(10, 1));
    keys(cx, "f3");
    assert_eq!(active(&view, cx), at(11, 1));
    keys(cx, "shift-f3");
    assert_eq!(active(&view, cx), at(8, 1));
}

#[ui::test]
fn a_find_begins_at_the_active_cell(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    click(&view, cx, 5, 1, Modifiers::default());
    keys(cx, "secondary-shift-f");
    cx.simulate_input("infra");
    settle(cx);
    keys(cx, "enter");
    assert_eq!((active(&view, cx), label(&view, cx)), (at(5, 1), Some("2 of 4".into())));

    // Text in no cell finds nothing and moves nothing.
    keys(cx, "secondary-a backspace");
    cx.simulate_input("zzz");
    settle(cx);
    assert_eq!(label(&view, cx).as_deref(), Some("No matches"));
    keys(cx, "enter");
    assert_eq!(active(&view, cx), at(5, 1));
    assert_eq!(label(&view, cx).as_deref(), Some("No matches"));
    // Nothing typed into the bar reached a cell.
    assert_eq!(common::text(&view, cx, 5, 1), "infra");
}

/// Rows of many columns, wider together than the window, so that the
/// first row runs under wherever a bar could float.
fn wide(rows: usize) -> Table {
    let specs = (0..16)
        .map(|at| ColumnSpec::new(&format!("c{at}"), &format!("C{at}"), ColumnType::Text))
        .collect();
    let mut table = Table::new(specs);
    for row in 0..rows {
        let values: Vec<Value> =
            (0..16).map(|at| Value::text(&format!("r{row} c{at} zurich"))).collect();
        table.push(&values).unwrap();
    }
    table
}

fn overlap(a: Bounds<Pixels>, b: Bounds<Pixels>) -> bool {
    a.left() < b.right() && b.left() < a.right() && a.top() < b.bottom() && b.top() < a.bottom()
}

/// No cell of the rows shown, and no title, lies under the bar.
fn uncovered(view: &Entity<GridView>, cx: &mut VisualTestContext, bar: &'static str) {
    let bar = cx.debug_bounds(bar).unwrap_or_else(|| panic!("the {bar} is drawn"));
    let (grid, rows) = view.read_with(cx, |view, _| (view.bounds(), view.visible_rows()));
    assert!(bar.bottom() <= grid.top(), "the bar {bar:?} reaches into the cells {grid:?}");
    for row in rows {
        for column in 0..16 {
            let cell = view.read_with(cx, |view, _| view.cell_bounds(row, column));
            if let Some(cell) = cell {
                assert!(!overlap(bar, cell), "cell {row}, {column} at {cell:?} is under {bar:?}");
            }
        }
    }
}

#[ui::test]
fn the_search_and_find_bars_cover_no_cell(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, wide(200));
    let before = view.read_with(cx, |view, _| view.cell_bounds(0, 15)).unwrap();
    keys(cx, "secondary-f");
    cx.simulate_input("zurich");
    settle(cx);
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 200);
    uncovered(&view, cx, "search-bar");
    // The cells moved down to make room, and are drawn whole.
    let after = view.read_with(cx, |view, _| view.cell_bounds(0, 15)).unwrap();
    assert!(after.top() > before.top(), "the first row stayed at {after:?}");

    // Back to the cells; keys that go to the first row show its cells
    // below the bar, the last column too.
    click(&view, cx, 3, 0, Modifiers::default());
    keys(cx, "pagedown pagedown pagedown");
    assert!(view.read_with(cx, |view, _| !view.visible_rows().contains(&0)));
    keys(cx, "secondary-up secondary-right");
    assert_eq!(active(&view, cx), at(0, 15));
    uncovered(&view, cx, "search-bar");
    let cell = view.read_with(cx, |view, _| view.cell_bounds(0, 15)).unwrap();
    let grid = view.read_with(cx, |view, _| view.bounds());
    assert!(cell.top() >= grid.top() && cell.right() <= grid.right(), "{cell:?} in {grid:?}");

    // The find bar takes the same strip, beside the search bar.
    keys(cx, "secondary-shift-f");
    cx.simulate_input("r0 ");
    settle(cx);
    uncovered(&view, cx, "search-bar");
    uncovered(&view, cx, "find-bar");
    keys(cx, "escape");
    // With both closed the cells take the strip back.
    click(&view, cx, 0, 0, Modifiers::default());
    keys(cx, "secondary-f");
    keys(cx, "secondary-a backspace escape");
    assert!(cx.debug_bounds("search-bar").is_none());
    let back = view.read_with(cx, |view, _| view.cell_bounds(0, 15)).unwrap();
    assert_eq!(back.top(), before.top());
}

#[ui::test]
fn opening_a_bar_keeps_the_active_cell_in_view(cx: &mut TestAppContext) {
    for open_bar in ["secondary-f", "secondary-shift-f"] {
        let (view, cx) = open_table(cx, wide(200));
        // The last row drawn whole.
        let (grid, rows) = view.read_with(cx, |view, _| (view.bounds(), view.visible_rows()));
        let last = rows
            .rev()
            .find(|row| {
                let cell = view.read_with(cx, |view, _| view.cell_bounds(*row, 0));
                cell.is_some_and(|cell| cell.bottom() <= grid.bottom())
            })
            .unwrap();
        click(&view, cx, last, 0, Modifiers::default());
        keys(cx, open_bar);
        common::next_frames(cx);
        let (grid, cell) =
            view.read_with(cx, |view, _| (view.bounds(), view.cell_bounds(last, 0).unwrap()));
        assert!(
            cell.top() >= grid.top() + Pixels::from(1.) && cell.bottom() <= grid.bottom(),
            "{open_bar}: the active cell {cell:?} shows in {grid:?}"
        );
        assert_eq!(active(&view, cx), at(last, 0));
    }
}

#[ui::test]
fn the_strip_stays_while_either_bar_is_open(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, wide(20));
    let top = |cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| view.cell_bounds(0, 0)).unwrap().top()
    };
    let before = top(cx);
    // Both open, the find bar last.
    keys(cx, "secondary-f");
    cx.simulate_input("zurich");
    click(&view, cx, 0, 0, Modifiers::default());
    keys(cx, "secondary-shift-f");
    cx.simulate_input("r1");
    settle(cx);
    let strip = top(cx);
    assert!(strip > before);
    // The search closed with the find bar open: the strip stays.
    click(&view, cx, 0, 0, Modifiers::default());
    keys(cx, "secondary-f escape");
    assert!(cx.debug_bounds("search-bar").is_none());
    assert!(cx.debug_bounds("find-bar").is_some());
    uncovered(&view, cx, "find-bar");
    assert_eq!(top(cx), strip, "the cells stay below the strip");
    // Then the find bar too: the cells take the strip back.
    click(&view, cx, 0, 0, Modifiers::default());
    keys(cx, "secondary-shift-f escape");
    assert!(cx.debug_bounds("find-bar").is_none());
    assert_eq!(top(cx), before);
}
