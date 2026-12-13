// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The parts of painted cells the pointer acts on, and how wide each
//! painter wants its column when it is fitted: a yes-or-no box takes
//! the pointing hand, a link's text too while the command key is held,
//! and bars, lines of numbers and boxes fit by what they draw rather
//! than by their text.

extern crate ui as gpui;

mod common;

use common::{open_table, settle};
use grid_core::{ColumnId, ColumnSpec, ColumnType, Table, Value};
use grid_gpui::{ART_FIT_REMS, FitColumn, GridView, LINK_TYPE, Painter};
use grid_interact::Cell;
use ui::{
    CursorStyle, Entity, Modifiers, MouseMoveEvent, Pixels, Point, TestAppContext,
    VisualTestContext, point, px,
};

fn table() -> Table {
    let specs = vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("done", "Done", ColumnType::Bool),
        ColumnSpec::new("site", "Site", ColumnType::Text).type_name(LINK_TYPE),
        ColumnSpec::new("part", "P", ColumnType::Float),
        ColumnSpec::new("trend", "T", ColumnType::Text),
    ];
    let mut table = Table::new(specs);
    for (name, site) in [("a", "example.org/one"), ("b", "")] {
        let row = [
            Value::text(name),
            Value::Bool(true),
            Value::text(site),
            Value::Float(0.123_456_789_012_345),
            Value::text("1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20"),
        ];
        table.push(&row).unwrap();
    }
    table
}

fn open(cx: &mut TestAppContext) -> (Entity<GridView>, &mut VisualTestContext) {
    let (view, cx) = open_table(cx, table());
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.set_column_painter(ColumnId::new("part"), Some(Painter::Progress), cx);
            state.set_column_painter(ColumnId::new("trend"), Some(Painter::Sparkline), cx);
        })
    });
    settle(cx);
    (view, cx)
}

fn hover(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_event(MouseMoveEvent { position: at, ..Default::default() });
    settle(cx);
}

/// Moves the pointer with the command key held.
fn hover_command(cx: &mut VisualTestContext, at: Point<Pixels>) {
    let modifiers =
        if cfg!(target_os = "macos") { Modifiers::command() } else { Modifiers::control() };
    cx.simulate_event(MouseMoveEvent { position: at, modifiers, ..Default::default() });
    settle(cx);
}

fn cursor(view: &Entity<GridView>, cx: &mut VisualTestContext) -> CursorStyle {
    view.read_with(cx, |view, cx| view.pointer_cursor(cx))
}

/// A point inside a cell, this far from its left and in its middle.
fn inside(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    row: usize,
    column: usize,
    from_left: f32,
) -> Point<Pixels> {
    let cell = view.read_with(cx, |view, _| view.cell_bounds(row, column)).expect("drawn");
    point(cell.origin.x + px(from_left), cell.center().y)
}

#[ui::test]
fn a_box_and_a_links_text_with_the_command_key_take_the_pointing_hand(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    // The box sits at the cell's padding.
    let at = inside(&view, cx, 0, 1, 12.);
    hover(cx, at);
    assert_eq!(cursor(&view, cx), CursorStyle::PointingHand, "a box flips");
    let cell = view.read_with(cx, |view, _| view.cell_bounds(0, 1)).unwrap();
    hover(cx, point(cell.right() - px(2.), cell.center().y));
    assert_eq!(cursor(&view, cx), CursorStyle::Arrow, "beside the box the cell selects");

    let at = inside(&view, cx, 0, 2, 14.);
    hover(cx, at);
    assert_eq!(cursor(&view, cx), CursorStyle::Arrow, "a plain press on a link selects");
    hover_command(cx, at);
    assert_eq!(cursor(&view, cx), CursorStyle::PointingHand, "a command press opens it");
    let at = inside(&view, cx, 1, 2, 14.);
    hover_command(cx, at);
    assert_eq!(cursor(&view, cx), CursorStyle::Arrow, "an empty link is no link");
    let at = inside(&view, cx, 0, 0, 14.);
    hover_command(cx, at);
    assert_eq!(cursor(&view, cx), CursorStyle::Arrow, "plain text selects");
}

#[ui::test]
fn painters_fit_their_column_by_what_they_draw(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let rem = cx.update(|window, _| f32::from(window.rem_size()));
    let fit = |view: &Entity<GridView>, cx: &mut VisualTestContext, column: usize| {
        view.update(cx, |view, cx| {
            view.state()
                .update(cx, |state, cx| state.click(Cell { row: 0, column }, false, false, cx))
        });
        settle(cx);
        cx.dispatch_action(FitColumn);
        settle(cx);
        view.read_with(cx, |view, cx| view.state().read(cx).widths()[column])
    };
    // A bar and a line of numbers fit their drawing, not their long text.
    let bar = fit(&view, cx, 3);
    let spark = fit(&view, cx, 4);
    assert!((bar - spark).abs() < 0.01, "{bar} and {spark}");
    assert!(bar > ART_FIT_REMS && bar < ART_FIT_REMS + 2.0, "{bar} rems");
    // A box fits its box, and its title when that is wider.
    let check = fit(&view, cx, 1);
    let line = cx.update(|window, _| f32::from(window.line_height())) / rem;
    assert!(check >= line && check < bar, "{check} rems");
    // Text fits its text.
    let site = fit(&view, cx, 2);
    assert!(site > 3.0, "{site} rems");
}

#[ui::test]
fn measure_gives_each_painter_its_width(cx: &mut TestAppContext) {
    let _ = cx;
    let (text, line, rem) = (px(40.), px(18.), px(16.));
    assert_eq!(Painter::Check.measure(text, line, rem), line);
    assert_eq!(Painter::Progress.measure(text, line, rem), rem * ART_FIT_REMS);
    assert_eq!(Painter::Sparkline.measure(px(4000.), line, rem), rem * ART_FIT_REMS);
    assert!(Painter::Pills.measure(text, line, rem) > text);
    assert_eq!(Painter::Pills.measure(px(0.), line, rem), px(0.));
    assert_eq!(Painter::Text.measure(text, line, rem), text);
    assert_eq!(Painter::Link.measure(text, line, rem), text);
}
