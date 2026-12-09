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
    // The first row is a group row, the second a row of it.
    assert_eq!(wash(&view, cx, 0), Some(group));
    assert_eq!(wash(&view, cx, 1), Some(stripe));
    assert_eq!(wash(&view, cx, 2), None);
}
