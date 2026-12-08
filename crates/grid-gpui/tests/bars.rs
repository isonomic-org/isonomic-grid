// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The status bar and the find bar on a grid in a headless window.

extern crate ui as gpui;

mod common;

use common::{active, click, keys, open, settle};
use grid_core::{ColumnId, Condition, Value};
use grid_gpui::{GridState, GridView, StatusText};
use grid_interact::Cell;
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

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
    assert_eq!(
        status(&view, cx),
        StatusText { rows: "12 rows".into(), filter: None, figures: Vec::new() }
    );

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
    assert_eq!(
        status(&view, cx),
        StatusText { rows: "4 of 12 rows".into(), filter: None, figures: Vec::new() }
    );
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
