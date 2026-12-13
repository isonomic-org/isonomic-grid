// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Column sizing in a headless window: fixed and flexible columns,
//! bounds, saved widths, and fitting every column to the width.

extern crate ui as gpui;

mod common;

use common::{open, open_table, settle};
use grid_core::{
    ColumnId, ColumnLayout, ColumnSpec, ColumnType, Density, GridViewState, Table, Value,
};
use grid_gpui::{FitAllColumns, GridState, GridView, KeepColumnsFitted};
use ui::{Action, Entity, Focusable as _, TestAppContext, VisualTestContext, px, size};

fn table() -> Table {
    let specs = vec![
        ColumnSpec::new("name", "Name", ColumnType::Text).flex(1.0),
        ColumnSpec::new("team", "Team", ColumnType::Text).width(8.0),
        ColumnSpec::new("note", "Note", ColumnType::Text).flex(2.0).max_width(40.0),
    ];
    let mut table = Table::new(specs);
    for index in 0..5 {
        table
            .push(&[Value::text(&format!("row {index}")), Value::text("core"), Value::Null])
            .unwrap();
    }
    table
}

fn state(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Entity<GridState> {
    view.read_with(cx, |view, _| view.state().clone())
}

fn widths(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<f32> {
    let state = state(view, cx);
    state.read_with(cx, |state, _| state.widths().to_vec())
}

fn available(view: &Entity<GridView>, cx: &mut VisualTestContext) -> f32 {
    let state = state(view, cx);
    state.read_with(cx, |state, _| state.available_width()).expect("a frame was drawn")
}

fn near(got: f32, want: f32) -> bool {
    (got - want).abs() < 0.01
}

fn act(view: &Entity<GridView>, cx: &mut VisualTestContext, action: Box<dyn Action>) {
    cx.update(|window, cx| {
        let focus = view.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        window.dispatch_action(action, cx);
    });
    settle(cx);
}

#[ui::test]
fn flexible_columns_share_what_the_fixed_one_leaves_and_follow_the_window(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    cx.simulate_resize(size(px(800.), px(400.)));
    settle(cx);
    let [name, team, note] = widths(&view, cx)[..] else { panic!("three columns") };
    let room = available(&view, cx);
    assert!(near(team, 8.0), "the fixed column keeps its width: {team}");
    assert!(near(note, 2.0 * name), "shares by factor: {name} and {note}");
    assert!(near(name + team + note, room), "they fill the grid: {room}");

    cx.simulate_resize(size(px(1000.), px(400.)));
    settle(cx);
    let wider = widths(&view, cx);
    assert!(near(wider[1], 8.0), "the fixed column is left as it was");
    assert!(wider[0] > name, "the flexible ones grow: {wider:?}");
    assert!(near(wider.iter().sum(), available(&view, cx)));

    // Past its maximum, the rest goes to the other flexible column.
    cx.simulate_resize(size(px(2400.), px(400.)));
    settle(cx);
    let wide = widths(&view, cx);
    assert!(near(wide[2], 40.0), "held at its maximum: {wide:?}");
    assert!(near(wide.iter().sum(), available(&view, cx)), "{wide:?} in {}", available(&view, cx));
}

#[ui::test]
fn densities_do_not_change_widths(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    let before = widths(&view, cx);
    let state = state(&view, cx);
    for density in [Density::Compact, Density::Comfortable, Density::Normal] {
        state.update(cx, |state, cx| state.set_density(density, cx));
        settle(cx);
        assert_eq!(widths(&view, cx), before, "{density:?}");
    }
}

#[ui::test]
fn a_flexible_column_set_to_a_width_becomes_fixed(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    let state = state(&view, cx);
    assert_eq!(state.read_with(cx, |state, _| state.flex(0)), Some(1.0));
    state.update(cx, |state, cx| state.set_width(0, 12.0, cx));
    settle(cx);
    assert_eq!(state.read_with(cx, |state, _| state.flex(0)), None);
    assert!(near(widths(&view, cx)[0], 12.0));
    // And flexible again.
    state.update(cx, |state, cx| state.set_flex(0, Some(3.0), cx));
    settle(cx);
    assert_eq!(state.read_with(cx, |state, _| state.flex(0)), Some(3.0));
}

#[ui::test]
fn widths_are_held_to_their_bounds(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 5);
    let state = state(&view, cx);
    let before = widths(&view, cx)[0];
    state.update(cx, |state, cx| {
        state.set_width(0, f32::NAN, cx);
        state.set_width(0, f32::INFINITY, cx);
    });
    assert_eq!(widths(&view, cx)[0], before, "not a number: unchanged");
    state.update(cx, |state, cx| state.set_width(0, 0.5, cx));
    assert_eq!(widths(&view, cx)[0], 2.0, "never under 2 rems");
    state.update(cx, |state, cx| state.set_width(0, 1e30, cx));
    assert_eq!(widths(&view, cx)[0], 500.0, "never over 500 rems");
}

#[ui::test]
fn a_column_is_held_to_its_own_maximum(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    let state = state(&view, cx);
    state.update(cx, |state, cx| state.set_width(2, 1e30, cx));
    assert_eq!(state.read_with(cx, |state, _| state.widths()[2]), 40.0);
}

#[ui::test]
fn saved_widths_and_factors_restore_by_column(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    let state = state(&view, cx);
    let saved = GridViewState {
        columns: vec![
            ColumnLayout { column: ColumnId::new("gone"), width: 9.0 },
            ColumnLayout { column: ColumnId::new("team"), width: 1e30 },
            ColumnLayout { column: ColumnId::new("note"), width: 12.0 },
            ColumnLayout { column: ColumnId::new("name"), width: f32::NAN },
        ],
        flex: [("note", 0.0), ("team", 2.0), ("gone", 1.0), ("name", f32::NAN)]
            .map(|(id, flex)| (ColumnId::new(id), flex))
            .into(),
        ..GridViewState::default()
    };
    let skipped = state.update(cx, |state, cx| state.set_view_state(&saved, cx));
    assert_eq!(skipped.len(), 1, "only the lost column is said: {skipped:?}");
    state.read_with(cx, |state, _| {
        assert_eq!(state.flex(0), Some(2.0), "team is flexible as saved");
        assert_eq!(state.flex(1), None, "note is fixed as saved");
        assert_eq!(state.flex(2), Some(1.0), "name follows its declaration");
        assert_eq!(state.widths()[1], 12.0);
    });
    let again = state.update(cx, |state, _| state.view_state());
    assert_eq!(again.flex.len(), 2, "{:?}", again.flex);
    assert!(!again.fit_width);
    let fitted = GridViewState { fit_width: true, ..again };
    state.update(cx, |state, cx| state.set_view_state(&fitted, cx));
    settle(cx);
    assert!(state.read_with(cx, |state, _| state.fits_width()));
    let total: f32 = widths(&view, cx).iter().sum();
    assert!(near(total, available(&view, cx)), "fitted as the view is shown");
}

#[ui::test]
fn fit_to_width_fills_the_grid_and_keeps_proportions(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 20);
    let state = state(&view, cx);
    state.update(cx, |state, cx| {
        state.set_width(0, 10.0, cx);
        state.set_width(1, 10.0, cx);
        state.set_width(2, 20.0, cx);
        // Pinned columns are fitted too.
        state.pin_columns(1, 0, cx);
    });
    settle(cx);
    let room = available(&view, cx);
    act(&view, cx, Box::new(FitAllColumns));
    let fitted = widths(&view, cx);
    assert!(near(fitted.iter().sum(), room), "{fitted:?} in {room}");
    assert!(near(fitted[2], 2.0 * fitted[0]), "{fitted:?}");
    let total = view.read_with(cx, |view, cx| view.state().read(cx).available_width());
    assert!(total.is_some());

    // Keeping them fitted refits when the window changes.
    act(&view, cx, Box::new(KeepColumnsFitted));
    assert!(state.read_with(cx, |state, _| state.fits_width()));
    cx.simulate_resize(size(px(2400.), px(400.)));
    settle(cx);
    let wider = widths(&view, cx);
    assert!(near(wider.iter().sum(), available(&view, cx)), "{wider:?}");
    assert!(wider[0] > fitted[0], "{wider:?} {fitted:?}");
    act(&view, cx, Box::new(KeepColumnsFitted));
    assert!(!state.read_with(cx, |state, _| state.fits_width()));
    cx.simulate_resize(size(px(2000.), px(400.)));
    settle(cx);
    assert_eq!(widths(&view, cx), wider, "no longer fitted");
}

#[ui::test]
fn fitting_a_narrow_grid_leaves_columns_at_their_minimums(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 5);
    cx.simulate_resize(size(px(40.), px(300.)));
    settle(cx);
    let state = state(&view, cx);
    state.update(cx, |state, cx| state.fit_to_width(cx));
    settle(cx);
    let narrow = widths(&view, cx);
    assert!(narrow.iter().all(|width| *width == 2.0), "{narrow:?}");
}

#[ui::test]
fn a_column_declared_to_fit_its_text_is_fitted_when_shown(cx: &mut TestAppContext) {
    let specs = vec![
        ColumnSpec::new("code", "C", ColumnType::Text).fit_content(),
        ColumnSpec::new("wide", "W", ColumnType::Text).fit_content().min_width(30.0),
        ColumnSpec::new("plain", "P", ColumnType::Text),
    ];
    let mut table = Table::new(specs);
    for _ in 0..3 {
        table.push(&[Value::text("ab"), Value::text("ab"), Value::text("ab")]).unwrap();
    }
    let (view, cx) = open_table(cx, table);
    common::next_frames(cx);
    let fitted = widths(&view, cx);
    assert!(fitted[0] < 10.0, "narrower than the starting width: {fitted:?}");
    assert_eq!(fitted[1], 30.0, "within its minimum");
    assert_eq!(fitted[2], 10.0, "a column not declared so keeps its width");
    // Fitted once: a width set afterwards stays.
    let state = state(&view, cx);
    state.update(cx, |state, cx| state.set_width(0, 15.0, cx));
    common::next_frames(cx);
    assert_eq!(widths(&view, cx)[0], 15.0);
}

#[ui::test]
fn columns_start_at_their_types_widths(cx: &mut TestAppContext) {
    let specs = vec![
        ColumnSpec::new("done", "Done", ColumnType::Bool),
        ColumnSpec::new("n", "N", ColumnType::Int),
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("at", "At", ColumnType::DateTime),
        ColumnSpec::new("wide", "Wide", ColumnType::Bool).width(9.0),
    ];
    let (view, cx) = open_table(cx, Table::new(specs));
    assert_eq!(widths(&view, cx), [5.0, 8.0, 10.0, 12.0, 9.0]);
    // A view saved with the number column missing, then shown again,
    // starts it at its type's width.
    let state = state(&view, cx);
    let saved = GridViewState {
        columns: vec![ColumnLayout { column: ColumnId::new("done"), width: 7.0 }],
        ..GridViewState::default()
    };
    state.update(cx, |state, cx| state.set_view_state(&saved, cx));
    settle(cx);
    assert_eq!(widths(&view, cx), [7.0]);
    state.update(cx, |state, cx| state.show_column(&ColumnId::new("n"), 1, cx));
    settle(cx);
    assert_eq!(widths(&view, cx), [7.0, 8.0]);
}
