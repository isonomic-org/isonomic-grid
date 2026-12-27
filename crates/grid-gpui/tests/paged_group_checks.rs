// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A group row's box over a paged source: the group's rows, loaded or
//! not, are asked of the source, and a press ticks or clears them all.

extern crate ui as gpui;

mod common;
mod paged_support;

use grid_core::{ColumnId, Expansion, RowId, ViewQuery};
use grid_gpui::{CheckState, GridState, GridView};
use grid_interact::RowSelection;
use grid_query::{DelayedSource, MemorySource, PagedConfig};
use paged_support::{LATENCY, Source, open, pump, with};
use ui::{AppContext as _, Entity, TestAppContext, VisualTestContext};

/// A paged grid of 3,000 rows grouped by team, every group closed,
/// with the column of boxes drawn.
fn grouped(cx: &mut TestAppContext) -> (Source, Entity<GridView>, &mut VisualTestContext) {
    let (source, view, cx) = open(cx, 3_000);
    with(&view, cx, |state, cx| {
        state.set_row_checkboxes(true, cx);
        let query = ViewQuery {
            group_by: vec![ColumnId::new("team")],
            expanded: Expansion::None,
            ..ViewQuery::default()
        };
        state.set_query(query, cx);
    });
    pump(&source, &view, cx);
    (source, view, cx)
}

/// The view row of the group whose key is `team`.
fn group(view: &Entity<GridView>, cx: &mut VisualTestContext, team: &str) -> usize {
    let rows = with(view, cx, |state, _| state.row_count());
    (0..rows)
        .find(|row| {
            with(view, cx, |state, _| {
                state.is_group(*row) && (0..3).any(|at| state.cell_text(*row, at).contains(team))
            })
        })
        .unwrap_or_else(|| panic!("a group {team}"))
}

fn selected(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<RowId> {
    with(view, cx, |state, _| match state.row_selection() {
        RowSelection::Only(rows) => rows.iter().copied().collect(),
        _ => panic!("only some rows"),
    })
}

#[ui::test]
fn a_closed_groups_box_ticks_every_row_it_holds_once_the_source_says(cx: &mut TestAppContext) {
    let (source, view, cx) = grouped(cx);
    let core = group(&view, cx, "core");
    assert_eq!(with(&view, cx, |state, _| state.group_check_state(core)), Some(CheckState::Empty));
    with(&view, cx, |state, cx| state.toggle_group_selected(core, cx));
    // Nothing is ticked until the group's rows are in.
    assert!(selected(&view, cx).is_empty());
    pump(&source, &view, cx);
    let ticked = selected(&view, cx);
    assert_eq!(ticked.len(), 1_000, "every row of the group, none loaded");
    assert_eq!(
        with(&view, cx, |state, _| state.group_row_ids(core)).map(|ids| ids.len()),
        Some(1_000)
    );
    assert_eq!(
        with(&view, cx, |state, _| state.group_check_state(core)),
        Some(CheckState::Checked)
    );
    let apps = group(&view, cx, "apps");
    // Another group's box asks for its rows and shows them unticked.
    with(&view, cx, |state, _| state.group_check_state(apps));
    pump(&source, &view, cx);
    assert_eq!(with(&view, cx, |state, _| state.group_check_state(apps)), Some(CheckState::Empty));
    // A row of the group unticked leaves the box mixed; a press ticks
    // them all again, and another clears them.
    with(&view, cx, |state, cx| {
        let mut rows = state.row_selection().clone();
        rows.set(ticked[0], false);
        state.set_row_selection(rows, cx);
    });
    assert_eq!(with(&view, cx, |state, _| state.group_check_state(core)), Some(CheckState::Mixed));
    with(&view, cx, |state, cx| state.toggle_group_selected(core, cx));
    assert_eq!(selected(&view, cx).len(), 1_000, "known rows tick at once");
    with(&view, cx, |state, cx| state.toggle_group_selected(core, cx));
    assert!(selected(&view, cx).is_empty());
}

#[ui::test]
fn a_groups_box_leaves_out_rows_the_rule_turns_down(cx: &mut TestAppContext) {
    let (source, view, cx) = grouped(cx);
    with(&view, cx, |state, cx| state.set_row_selectable(|id| id.0 % 2 == 0, cx));
    let core = group(&view, cx, "core");
    with(&view, cx, |state, cx| state.toggle_group_selected(core, cx));
    pump(&source, &view, cx);
    let ticked = selected(&view, cx);
    assert_eq!(ticked.len(), 500);
    assert!(ticked.iter().all(|id| id.0 % 2 == 0));
    assert_eq!(
        with(&view, cx, |state, _| state.group_check_state(core)),
        Some(CheckState::Checked)
    );
}

#[ui::test]
fn a_new_query_asks_for_the_groups_rows_again(cx: &mut TestAppContext) {
    let (source, view, cx) = grouped(cx);
    let core = group(&view, cx, "core");
    // With no row selected the box needs no rows; with one it asks.
    assert_eq!(with(&view, cx, |state, _| state.group_check_state(core)), Some(CheckState::Empty));
    assert_eq!(with(&view, cx, |state, _| state.group_row_ids(core)), None);
    let one = RowSelection::Only((0..4).map(RowId).collect());
    with(&view, cx, |state, cx| state.set_row_selection(one, cx));
    with(&view, cx, |state, _| state.group_check_state(core));
    pump(&source, &view, cx);
    assert_eq!(with(&view, cx, |state, _| state.group_check_state(core)), Some(CheckState::Mixed));
    assert!(with(&view, cx, |state, _| state.group_row_ids(core)).is_some());
    with(&view, cx, |state, cx| {
        let mut query = state.query().clone();
        query.search = "row 0001".to_owned();
        state.set_query(query, cx);
    });
    pump(&source, &view, cx);
    // The box drawn over the new query asked for the group's rows
    // under it.
    let core = group(&view, cx, "core");
    with(&view, cx, |state, _| state.group_check_state(core));
    pump(&source, &view, cx);
    let ids = with(&view, cx, |state, _| state.group_row_ids(core)).expect("the rows");
    assert_eq!(ids.len(), 33, "the rows the search keeps, not the 1,000 before");
}

#[ui::test]
fn a_press_on_a_group_past_the_gather_limit_says_why(cx: &mut TestAppContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let source = DelayedSource::new(MemorySource::new(common::table(3_000)), LATENCY);
    let boxed: Box<dyn grid_core::PagedSource> = Box::new(source.clone());
    let config = PagedConfig { block_rows: 100, max_gather_rows: 500, ..PagedConfig::default() };
    let (view, cx) = cx.add_window_view(move |_, cx| {
        let state = cx.new(|cx| GridState::paged_with(boxed, config, cx));
        GridView::new(state, cx)
    });
    common::settle(cx);
    with(&view, cx, |state, cx| {
        state.set_row_checkboxes(true, cx);
        let by = vec![ColumnId::new("team")];
        state.set_query(
            ViewQuery { group_by: by, expanded: Expansion::None, ..ViewQuery::default() },
            cx,
        );
    });
    pump(&source, &view, cx);
    let said = paged_support::refusals(&view, cx);
    let core = group(&view, cx, "core");
    with(&view, cx, |state, cx| state.toggle_group_selected(core, cx));
    pump(&source, &view, cx);
    assert!(selected(&view, cx).is_empty());
    let why = said.borrow().last().cloned().unwrap_or_default();
    assert!(why.starts_with("could not select the group's rows"), "{why}");
}
