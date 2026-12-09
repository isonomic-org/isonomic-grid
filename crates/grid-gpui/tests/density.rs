// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How much room the rows give their text: compact, normal and
//! comfortable rows, their text and boxes in the middle, kept by a
//! saved view.

extern crate ui as gpui;

mod common;

use common::{open_table, settle};
use grid_core::*;
use grid_gpui::{GridState, GridView};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    settle(cx);
    out
}

fn row_height(view: &Entity<GridView>, cx: &mut VisualTestContext) -> f32 {
    f32::from(view.read_with(cx, |view, _| view.cell_bounds(0, 0)).unwrap().size.height)
}

fn table() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("done", "Done", ColumnType::Bool),
    ]);
    for at in 0..30 {
        table.push(&[Value::text(&format!("row {at}")), Value::Bool(false)]).unwrap();
    }
    table
}

#[ui::test]
fn rows_are_shorter_when_compact_and_taller_when_comfortable(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    assert_eq!(with(&view, cx, |state, _| state.density()), Density::Normal);
    let normal = row_height(&view, cx);
    with(&view, cx, |state, cx| state.set_density(Density::Compact, cx));
    let compact = row_height(&view, cx);
    with(&view, cx, |state, cx| state.set_density(Density::Comfortable, cx));
    let comfortable = row_height(&view, cx);
    assert!(compact < normal && normal < comfortable, "{compact} {normal} {comfortable}");
    // A box is still pressed where it is drawn, in the middle.
    with(&view, cx, |state, cx| state.set_density(Density::Compact, cx));
    let bounds = view.read_with(cx, |view, _| view.cell_bounds(2, 1)).unwrap();
    let middle = ui::point(bounds.origin.x + ui::px(12.), bounds.center().y);
    cx.simulate_click(middle, Modifiers::default());
    settle(cx);
    let done = with(&view, cx, |state, _| state.table().get(2, 1));
    assert_eq!(done, Value::Bool(true));
    // In a comfortable row the box sits lower, in the middle: a press
    // near its bottom lands on it, as one at the old top would not.
    with(&view, cx, |state, cx| state.set_density(Density::Comfortable, cx));
    let bounds = view.read_with(cx, |view, _| view.cell_bounds(4, 1)).unwrap();
    let low = ui::point(bounds.origin.x + ui::px(12.), bounds.center().y + ui::px(8.));
    cx.simulate_click(low, Modifiers::default());
    settle(cx);
    assert_eq!(with(&view, cx, |state, _| state.table().get(4, 1)), Value::Bool(true));
}

#[ui::test]
fn a_saved_view_keeps_the_density(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    with(&view, cx, |state, cx| state.set_density(Density::Comfortable, cx));
    let saved = with(&view, cx, |state, _| state.view_state());
    assert_eq!(saved.density, Density::Comfortable);
    with(&view, cx, |state, cx| drop(state.set_view_state(&GridViewState::default(), cx)));
    assert_eq!(with(&view, cx, |state, _| state.density()), Density::Normal);
    with(&view, cx, |state, cx| drop(state.set_view_state(&saved, cx)));
    assert_eq!(with(&view, cx, |state, _| state.density()), Density::Comfortable);
}

#[ui::test]
fn the_first_row_shown_stays_first_when_the_density_changes(cx: &mut TestAppContext) {
    let mut long = Table::new(vec![ColumnSpec::new("name", "Name", ColumnType::Text)]);
    for at in 0..500 {
        long.push(&[Value::text(&format!("row {at}"))]).unwrap();
    }
    let (view, cx) = open_table(cx, long);
    with(&view, cx, |state, cx| state.scroll_to(0.0, 3_000.0, cx));
    let before = with(&view, cx, |state, _| state.view_state().scroll_anchor).expect("scrolled");
    with(&view, cx, |state, cx| state.set_density(Density::Compact, cx));
    settle(cx);
    let after = with(&view, cx, |state, _| state.view_state().scroll_anchor);
    assert_eq!(after, Some(before));
}
