// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Lines between rows and columns, turned on and off; stripes by view
//! position; borders a host's rule puts on cells, following their row.

extern crate ui as gpui;

mod common;

use common::{open, settle};
use grid_core::RowId;
use grid_gpui::{CellBorders, GridLines, GridTheme, GridView};
use ui::{Bounds, Entity, Pixels, TestAppContext, VisualTestContext, hsla};

fn lines(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<Bounds<Pixels>> {
    view.read_with(cx, |view, _| view.drawn_lines())
}

fn horizontal(all: &[Bounds<Pixels>]) -> usize {
    all.iter().filter(|line| line.size.width > line.size.height).count()
}

fn vertical(all: &[Bounds<Pixels>]) -> usize {
    all.iter().filter(|line| line.size.height > line.size.width).count()
}

fn rows_in_view(view: &Entity<GridView>, cx: &mut VisualTestContext) -> usize {
    view.read_with(cx, |view, _| {
        let bottom = view.bounds().bottom();
        let shown = |row: &usize| view.cell_bounds(*row, 0).is_some_and(|b| b.top() < bottom);
        (0..30).filter(shown).count()
    })
}

fn set(view: &Entity<GridView>, cx: &mut VisualTestContext, lines: GridLines) {
    view.update(cx, |view, cx| view.set_grid_lines(lines, cx));
    settle(cx);
}

#[ui::test]
fn a_line_under_each_row_by_default_and_none_between_columns(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30);
    assert_eq!(view.read_with(cx, |view, _| view.grid_lines()), GridLines::default());
    let drawn = lines(&view, cx);
    let shown = rows_in_view(&view, cx);
    assert!(shown > 3);
    // The header's line, and one under each row drawn but a part-shown
    // last one whose line falls past the cells.
    let rows = horizontal(&drawn) - 1;
    assert!(rows == shown || rows + 1 == shown, "{rows} lines for {shown} rows");
    assert_eq!(vertical(&drawn), 0);

    // Pinning a column adds the line along its edge.
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.pin_columns(1, 0, cx)));
    settle(cx);
    assert_eq!(vertical(&lines(&view, cx)), 1);
}

#[ui::test]
fn lines_turn_on_and_off_each_way(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30);
    set(&view, cx, GridLines::new(false, false));
    assert_eq!(horizontal(&lines(&view, cx)), 1, "the header's line stays");
    set(&view, cx, GridLines::new(false, true));
    // One line per column in view: the three columns.
    assert_eq!(vertical(&lines(&view, cx)), 3);
    // A column of no width still has its one line, and nothing panics.
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.set_width(1, 0.0, cx)));
    settle(cx);
    assert_eq!(vertical(&lines(&view, cx)), 3);
}

#[ui::test]
fn an_empty_table_still_draws_the_header_line(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 0);
    set(&view, cx, GridLines::new(true, true));
    let drawn = lines(&view, cx);
    assert_eq!(horizontal(&drawn), 1);
}

#[ui::test]
fn stripes_follow_the_view_order_not_the_row(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    let stripe = hsla(0.6, 0.2, 0.5, 0.1);
    view.update(cx, |view, cx| {
        view.set_theme(GridTheme { stripe: Some(stripe), ..Default::default() }, cx)
    });
    settle(cx);
    let washes = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| (0..6).map(|row| view.drawn_wash(row, 0)).collect::<Vec<_>>())
    };
    let before = washes(&view, cx);
    // Sorting by name descending reverses the rows; the second position
    // keeps its stripe.
    for _ in 0..2 {
        view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.sort_by(0, cx)));
    }
    settle(cx);
    assert_eq!(washes(&view, cx), before);
    assert_eq!(before[1], Some(stripe));
    assert_eq!(before[0], None);
}

#[ui::test]
fn a_border_rule_draws_on_its_row_wherever_it_goes(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    set(&view, cx, GridLines::new(false, false));
    view.update(cx, |view, cx| {
        view.set_cell_borders(
            |row, column| match (row, column.as_str()) {
                (RowId(2), "name") => CellBorders::all(),
                (RowId(4), _) => CellBorders::new(false, true, false, false),
                _ => CellBorders::default(),
            },
            cx,
        )
    });
    settle(cx);
    // The header's line, four sides of one cell, three cells' bottoms.
    assert_eq!(lines(&view, cx).len(), 1 + 4 + 3);
    let cell = view.read_with(cx, |view, _| view.cell_bounds(1, 0)).unwrap();
    assert!(lines(&view, cx).iter().any(|line| line.origin == cell.origin));
    // Sorted the other way, row 2 is fifth from the top.
    for _ in 0..2 {
        view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.sort_by(0, cx)));
    }
    settle(cx);
    let cell = view.read_with(cx, |view, _| view.cell_bounds(4, 0)).unwrap();
    assert!(lines(&view, cx).iter().any(|line| line.origin == cell.origin));
    view.update(cx, |view, cx| view.clear_cell_borders(cx));
    settle(cx);
    assert_eq!(lines(&view, cx).len(), 1);
}

#[ui::test]
fn group_rows_take_their_own_line_color(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    let theme = view.read_with(cx, |view, cx| view.drawn_theme(cx));
    assert_eq!(theme.group_lines, theme.lines, "the lines' color by default");
    let own = hsla(0.1, 0.5, 0.5, 1.0);
    view.update(cx, |view, cx| {
        view.set_theme(GridTheme { group_lines: Some(own), ..Default::default() }, cx)
    });
    let theme = view.read_with(cx, |view, cx| view.drawn_theme(cx));
    assert_eq!(theme.group_lines, Some(own));
}
