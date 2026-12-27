// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A grid from rows of a Rust type in one call, and its edits read
//! back as that type.

extern crate ui as gpui;

mod common;

use common::{settle, text};
use grid_core::GridRow;
use grid_derive::GridRow;
use grid_gpui::{GridState, GridView};
use ui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};

#[derive(GridRow, Clone, Debug, PartialEq)]
struct City {
    name: String,
    people: i64,
    #[grid(hide)]
    code: String,
}

fn open(
    cx: &mut TestAppContext,
    rows: Vec<City>,
) -> (Entity<GridView>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| {
            GridState::from_rows(&rows, cx)
                .unwrap_or_else(|_| GridState::new(grid_core::Table::new(Vec::new()), cx))
        });
        let view = GridView::new(state, cx);
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
        view
    });
    settle(vcx);
    (view, vcx)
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

fn city(name: &str, people: i64) -> City {
    City { name: name.into(), people, code: name.to_lowercase() }
}

#[ui::test]
fn a_grid_from_rows_shows_them_and_reads_edits_back(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, vec![city("Oslo", 700), city("Lima", 9_000)]);
    assert_eq!(with(&view, cx, |state, _| state.column_count()), 2, "the code is hidden");
    assert_eq!(text(&view, cx, 1, 0), "Lima");
    with(&view, cx, |state, cx| state.set_cell_text(0, 1, "701", cx)).unwrap();
    let back = with(&view, cx, |state, _| state.table().rows_as::<City>());
    assert_eq!(back[0].1, Some(city("Oslo", 701)));
    assert_eq!(City::columns().len(), 3);
}

#[ui::test]
fn no_rows_is_the_columns_and_the_empty_state(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, Vec::new());
    assert_eq!(with(&view, cx, |state, _| state.column_count()), 2);
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 0);
}
