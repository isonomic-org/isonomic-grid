// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Wrapped text and automatic row heights: a wrapped column's text
//! breaks onto lines, rows are measured when they first show and only
//! then, as tall as their text needs and no taller than the most, the
//! view stays still while rows above it settle, and a narrower column
//! or an edit measures again.

extern crate ui as gpui;

mod common;

use std::rc::Rc;

use common::{next_frames, open_table, settle};
use grid_core::{ColumnId, ColumnSpec, ColumnType, Table, Value};
use grid_gpui::{CellPainter, GridView, MOST_MEASURED_A_FRAME, MOST_ROW_REMS, PainterColors};
use ui::{Bounds, Entity, Pixels, VisualTestContext, Window, px};

const WORDS: &str = "the quick brown fox jumps over the lazy dog and runs far away";

/// Rows of a short name and a long note; every third note is short.
fn notes(rows: usize) -> Table {
    let specs = vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("note", "Note", ColumnType::Text),
    ];
    let mut table = Table::new(specs);
    for at in 0..rows {
        let note = if at % 3 == 0 { "short" } else { WORDS };
        table.push(&[Value::text(&format!("row {at:06}")), Value::text(note)]).unwrap();
    }
    table
}

fn wrap(view: &Entity<GridView>, cx: &mut VisualTestContext, auto: bool) {
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.set_width(1, 8.0, cx);
            state.set_column_wrap(ColumnId::new("note"), true, cx);
            state.set_auto_row_heights(auto, cx);
        })
    });
    next_frames(cx);
}

fn height(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize) -> f32 {
    f32::from(view.read_with(cx, |view, _| view.cell_bounds(row, 0)).expect("drawn").size.height)
}

fn top(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize) -> Pixels {
    view.read_with(cx, |view, _| view.cell_bounds(row, 0)).expect("drawn").top()
}

#[ui::test]
fn wrapped_text_makes_its_row_as_tall_as_its_lines(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open_table(cx, notes(30));
    let base = height(&view, cx, 0);
    wrap(&view, cx, true);
    // A short note keeps one line; a long one takes several.
    assert_eq!(height(&view, cx, 0), base);
    let tall = height(&view, cx, 1);
    let line = cx.update(|window, _| f32::from(window.line_height()));
    assert!(tall >= base + 2.0 * line, "{tall} for a line of {line}");
    // Every cell of the row takes its height, and the next row starts under it.
    let other = view.read_with(cx, |view, _| view.cell_bounds(1, 1)).unwrap();
    assert_eq!(f32::from(other.size.height), tall);
    assert_eq!(top(&view, cx, 2), top(&view, cx, 1) + px(tall));
}

#[ui::test]
fn without_automatic_heights_wrapped_text_keeps_the_row_height(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open_table(cx, notes(30));
    let base = height(&view, cx, 1);
    wrap(&view, cx, false);
    assert_eq!(height(&view, cx, 1), base);
    assert_eq!(view.read_with(cx, |view, cx| view.state().read(cx).measured_rows()), 0);
}

#[ui::test]
fn only_rows_that_show_are_measured(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open_table(cx, notes(1_000_000));
    wrap(&view, cx, true);
    let measured = view.read_with(cx, |view, cx| view.state().read(cx).measured_rows());
    assert!(measured > 0 && measured <= 4 * MOST_MEASURED_A_FRAME, "{measured} rows measured");
    // Far down, the rows there are measured as they show, and no more.
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.scroll_to(0.0, 1e7, cx)));
    next_frames(cx);
    let after = view.read_with(cx, |view, cx| view.state().read(cx).measured_rows());
    assert!(after > measured && after <= measured + 4 * MOST_MEASURED_A_FRAME, "{after}");
}

#[ui::test]
fn scrolling_up_into_rows_not_measured_keeps_the_top_row_still(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open_table(cx, notes(2_000));
    let base = height(&view, cx, 0);
    wrap(&view, cx, true);
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.set_row_numbers(true, cx)));
    // Jump far down: the rows there are measured as they show.
    let y = 1_500.0 * f64::from(base);
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.scroll_to(0.0, y, cx)));
    next_frames(cx);
    let first = view.read_with(cx, |view, _| view.drawn_row_numbers())[0].0;
    let at = top(&view, cx, first);
    // Up by three rows at the estimate: rows not measured come into view
    // above, are measured, and the row that was first stays where the
    // scroll left it, three estimated rows down.
    let up = y - 3.0 * f64::from(base);
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.scroll_to(0.0, up, cx)));
    next_frames(cx);
    let above = (first - 3..first).map(|row| height(&view, cx, row));
    assert!(above.into_iter().any(|h| h > base), "measured taller");
    assert_eq!(top(&view, cx, first), at + px(3.0 * base));
}

#[ui::test]
fn a_narrower_column_measures_the_rows_again(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open_table(cx, notes(30));
    wrap(&view, cx, true);
    let tall = height(&view, cx, 1);
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.set_width(1, 5.0, cx)));
    next_frames(cx);
    assert!(height(&view, cx, 1) > tall);
}

#[ui::test]
fn an_edit_that_lengthens_a_cell_makes_its_row_taller(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open_table(cx, notes(30));
    wrap(&view, cx, true);
    let (short, below) = (height(&view, cx, 3), top(&view, cx, 4));
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.set_cell_text(3, 1, WORDS, cx)).unwrap()
    });
    next_frames(cx);
    let grown = height(&view, cx, 3) - short;
    assert!(grown > 0.0);
    assert_eq!(top(&view, cx, 4), below + px(grown), "the rows below move down");
}

#[ui::test]
fn a_megabyte_of_text_is_no_taller_than_the_most(cx: &mut gpui::TestAppContext) {
    let mut table = notes(3);
    let id = table.row_id(1).unwrap();
    let huge = "word ".repeat((1 << 20) / 5 - 1);
    table.set(id, 1, &Value::text(&huge)).unwrap();
    let (view, cx) = open_table(cx, table);
    wrap(&view, cx, true);
    let rem = cx.update(|window, _| f32::from(window.rem_size()));
    let tall = height(&view, cx, 1);
    assert!(tall <= MOST_ROW_REMS * rem && tall > height(&view, cx, 0));
}

#[ui::test]
fn wrapping_is_saved_with_the_view(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open_table(cx, notes(30));
    wrap(&view, cx, true);
    let saved = view.update(cx, |view, cx| view.state().update(cx, |s, _| s.view_state()));
    assert_eq!(saved.wrapped, vec![ColumnId::new("note")]);
    assert!(saved.auto_row_heights);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.set_column_wrap(ColumnId::new("note"), false, cx);
            state.set_auto_row_heights(false, cx);
            _ = state.set_view_state(&saved, cx);
        })
    });
    next_frames(cx);
    assert!(
        view.read_with(cx, |view, cx| view.state().read(cx).column_wraps(&ColumnId::new("note")))
    );
    assert!(height(&view, cx, 1) > height(&view, cx, 0));
}

/// A painter three lines tall.
struct Tall;

impl CellPainter for Tall {
    fn paint(&self, _: &Value, _: Bounds<Pixels>, _: PainterColors, _: &mut Window) {}

    fn height(&self, _: &Value, _: Pixels, line: Pixels) -> Option<Pixels> {
        Some(line * 3.0)
    }
}

#[ui::test]
fn a_painter_can_ask_for_a_height(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open_table(cx, notes(30));
    let base = height(&view, cx, 0);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.set_cell_painter(ColumnId::new("name"), Some(Rc::new(Tall)), cx);
            state.set_auto_row_heights(true, cx);
        })
    });
    next_frames(cx);
    let line = cx.update(|window, _| f32::from(window.line_height()));
    assert_eq!(height(&view, cx, 0), base + 2.0 * line);
    settle(cx);
}

#[ui::test]
fn the_column_menu_wraps_text_and_fits_rows_to_it(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open_table(cx, notes(30));
    let base = height(&view, cx, 1);
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.set_width(1, 8.0, cx)));
    settle(cx);
    common::press_entry(&view, cx, (1, 1), "Wrap text");
    common::press_entry(&view, cx, (1, 1), "Fit rows to their text");
    next_frames(cx);
    assert!(
        view.read_with(cx, |view, cx| view.state().read(cx).column_wraps(&ColumnId::new("note")))
    );
    assert!(height(&view, cx, 1) > base);
    common::press_entry(&view, cx, (1, 1), "Wrap text");
    next_frames(cx);
    assert_eq!(height(&view, cx, 1), base, "one line again");
}
