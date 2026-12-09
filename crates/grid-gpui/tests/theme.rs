// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The grid's own colors over the component library's theme: striped
//! rows, group rows on a color of their own, and back to the library's.

extern crate ui as gpui;

mod common;

use common::{open, settle};
use grid_core::*;
use grid_gpui::{GridTheme, GridView};
use ui::{Entity, VisualTestContext, hsla};

fn set(view: &Entity<GridView>, cx: &mut VisualTestContext, theme: GridTheme) {
    view.update(cx, |view, cx| view.set_theme(theme, cx));
    settle(cx);
}

fn wash(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize) -> Option<ui::Hsla> {
    view.read_with(cx, |view, _| view.drawn_wash(row, 0))
}

#[ui::test]
fn every_second_row_is_striped_when_the_host_asks(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, 10);
    // The library's theme alone: no stripes.
    assert_eq!(view.read_with(cx, |view, _| view.theme()), GridTheme::default());
    assert_eq!((wash(&view, cx, 0), wash(&view, cx, 1)), (None, None));
    let stripe = hsla(0.6, 0.2, 0.5, 0.1);
    set(&view, cx, GridTheme { stripe: Some(stripe), ..Default::default() });
    for row in 0..6 {
        let expected = (row % 2 == 1).then_some(stripe);
        assert_eq!(wash(&view, cx, row), expected, "row {row}");
    }
    // Every column of the row.
    assert_eq!(view.read_with(cx, |view, _| view.drawn_wash(1, 2)), Some(stripe));
    // Back to the library's.
    set(&view, cx, GridTheme::default());
    assert_eq!(wash(&view, cx, 1), None);
}

#[ui::test]
fn group_rows_take_their_own_color_and_no_stripe(cx: &mut ui::TestAppContext) {
    let (view, cx) = open(cx, 9);
    let (group, stripe) = (hsla(0.1, 0.5, 0.5, 0.2), hsla(0.6, 0.2, 0.5, 0.1));
    let theme =
        GridTheme { group_background: Some(group), stripe: Some(stripe), ..Default::default() };
    set(&view, cx, theme);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.group_by(vec![ColumnId::new("team")], cx))
    });
    settle(cx);
    // The first row is a group row, on its color over the background;
    // the second a row of it.
    let background = view.read_with(cx, |view, cx| view.drawn_theme(cx).background.unwrap());
    assert_eq!(wash(&view, cx, 0), Some(background.blend(group)));
    assert_eq!(wash(&view, cx, 1), Some(stripe));
    assert_eq!(wash(&view, cx, 2), None);
}

#[ui::test]
fn colors_left_out_are_the_librarys_and_those_set_are_the_hosts(cx: &mut ui::TestAppContext) {
    use ui::component::ActiveTheme as _;
    let (view, cx) = open(cx, 3);
    let drawn = view.read_with(cx, |view, cx| view.drawn_theme(cx));
    let library = cx.update(|_, cx| cx.theme().clone());
    assert_eq!(drawn.background, Some(library.background));
    assert_eq!(drawn.foreground, Some(library.foreground));
    assert_eq!(drawn.lines, Some(library.border));
    assert_eq!(drawn.active, Some(library.caret));
    // Washes over the background unless set.
    let fills = cx.update(|_, cx| ui::component::press_fills(library.background, cx));
    assert_eq!((drawn.hover, drawn.pressed), (Some(fills.0), Some(fills.1)));
    // Titles sit on the grid's background unless set.
    assert_eq!(drawn.header_background, drawn.background);
    assert_eq!((drawn.stripe, drawn.group_background), (None, None));
    let (band, line, hover) =
        (hsla(0.3, 0.3, 0.9, 1.0), hsla(0.0, 0.0, 0.5, 1.0), hsla(0.5, 0.5, 0.5, 0.3));
    let theme = GridTheme {
        header_background: Some(band),
        lines: Some(line),
        hover: Some(hover),
        ..Default::default()
    };
    set(&view, cx, theme);
    let drawn = view.read_with(cx, |view, cx| view.drawn_theme(cx));
    assert_eq!(
        (drawn.header_background, drawn.lines, drawn.hover),
        (Some(band), Some(line), Some(hover))
    );
    assert_eq!(drawn.background, Some(library.background));
    // A color that lets the background through is drawn over it once.
    let clear = hsla(0.3, 0.3, 0.9, 0.5);
    set(&view, cx, GridTheme { header_background: Some(clear), ..Default::default() });
    let drawn = view.read_with(cx, |view, cx| view.drawn_theme(cx));
    assert_eq!(drawn.header_background, Some(library.background.blend(clear)));
}
