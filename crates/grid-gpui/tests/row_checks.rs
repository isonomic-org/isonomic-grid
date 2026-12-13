// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rows selected as rows: the column of boxes before the cells, the
//! header's box for every row, Shift runs, and the rows held by ID
//! through a sort, a filter and a delete.

extern crate ui as gpui;

mod common;

use common::{keys, open, open_table, settle, table};
use grid_core::{ColumnId, Direction, RowId, SortKey, Value, ViewQuery};
use grid_gpui::{AccessibleRole, CheckState, GridView};
use grid_interact::RowSelection;
use ui::{Entity, Modifiers, Pixels, Point, VisualTestContext, point, px};

/// The middle of a row's box, or the header's for `None`.
fn on_box(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    row: Option<usize>,
) -> Point<Pixels> {
    let slot = view.read_with(cx, |view, _| view.row_checkbox_bounds(row)).expect("drawn");
    slot.center()
}

fn press(view: &Entity<GridView>, cx: &mut VisualTestContext, row: Option<usize>, shift: bool) {
    let at = on_box(view, cx, row);
    cx.simulate_click(at, if shift { Modifiers::shift() } else { Modifiers::none() });
    settle(cx);
}

fn show(view: &Entity<GridView>, cx: &mut VisualTestContext) {
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.set_row_checkboxes(true, cx)));
    settle(cx);
}

fn selected(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<usize> {
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, _| {
            (0..state.row_count()).filter(|row| state.is_row_selected(*row)).collect()
        })
    })
}

fn header(view: &Entity<GridView>, cx: &mut VisualTestContext) -> CheckState {
    view.update(cx, |view, cx| view.state().update(cx, |state, _| state.all_rows_state()))
}

#[ui::test]
fn the_column_moves_the_cells_right_and_draws_a_box_per_row(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 5);
    let before = view.read_with(cx, |view, _| view.cell_bounds(0, 0)).unwrap();
    assert!(view.read_with(cx, |view, _| view.row_checkbox_bounds(None)).is_none());
    show(&view, cx);
    let after = view.read_with(cx, |view, _| view.cell_bounds(0, 0)).unwrap();
    let slot = view.read_with(cx, |view, _| view.row_checkbox_bounds(Some(0))).unwrap();
    assert!(after.origin.x > before.origin.x, "the cells start after the column");
    assert_eq!(slot.right(), after.origin.x);
    assert_eq!(slot.origin.y, after.origin.y);
    for row in 0..5 {
        let drawn = view.read_with(cx, |view, _| view.drawn_row_check(Some(row)));
        assert_eq!(drawn, Some(CheckState::Empty));
    }
    assert_eq!(view.read_with(cx, |view, _| view.drawn_row_check(None)), Some(CheckState::Empty));
}

#[ui::test]
fn a_press_ticks_a_row_and_shift_runs_from_the_last(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 10);
    show(&view, cx);
    press(&view, cx, Some(2), false);
    assert_eq!(selected(&view, cx), vec![2]);
    press(&view, cx, Some(5), true);
    assert_eq!(selected(&view, cx), vec![2, 3, 4, 5]);
    assert_eq!(header(&view, cx), CheckState::Mixed);
    assert_eq!(view.read_with(cx, |view, _| view.drawn_row_check(None)), Some(CheckState::Mixed));
    assert_eq!(
        view.read_with(cx, |view, _| view.drawn_row_check(Some(3))),
        Some(CheckState::Checked)
    );
    // The selected rows are washed as selected cells are.
    let drawn = view.update(cx, |view, cx| view.state().update(cx, |s, _| s.selection().clone()));
    assert!(!drawn.contains(grid_interact::Cell { row: 3, column: 1 }), "cells are not selected");
    // A press again unticks; Shift from there unticks the run.
    press(&view, cx, Some(4), false);
    assert_eq!(selected(&view, cx), vec![2, 3, 5]);
    press(&view, cx, Some(2), true);
    assert_eq!(selected(&view, cx), vec![5]);
    // The cell selection is its own: the press moved no active cell.
    assert_eq!(common::active(&view, cx), grid_interact::Cell::default());
}

#[ui::test]
fn the_header_box_selects_every_row_then_none(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 10);
    show(&view, cx);
    press(&view, cx, None, false);
    assert_eq!(selected(&view, cx), (0..10).collect::<Vec<_>>());
    assert_eq!(header(&view, cx), CheckState::Checked);
    let rows = view.read_with(cx, |view, cx| view.state().read(cx).row_selection().clone());
    assert_eq!(rows, RowSelection::AllExcept(Default::default()), "no row is listed");
    press(&view, cx, Some(3), false);
    assert_eq!(header(&view, cx), CheckState::Mixed);
    let count = view.update(cx, |view, cx| view.state().update(cx, |s, _| s.row_selection_count()));
    assert_eq!(count, 9);
    // Mixed: the header's box selects all again; then clears.
    press(&view, cx, None, false);
    assert_eq!(header(&view, cx), CheckState::Checked);
    press(&view, cx, None, false);
    assert_eq!(header(&view, cx), CheckState::Empty);
    assert!(selected(&view, cx).is_empty());
}

#[ui::test]
fn rows_stay_selected_by_id_through_a_sort_and_a_filter(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 10);
    show(&view, cx);
    press(&view, cx, Some(2), false);
    press(&view, cx, Some(5), false);
    let ids = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        view.update(cx, |view, cx| view.state().update(cx, |s, _| s.selected_rows()))
    };
    assert_eq!(ids(&view, cx), vec![RowId(3), RowId(6)]);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let query = ViewQuery {
                sort: vec![SortKey { column: ColumnId::new("n"), direction: Direction::Ascending }],
                ..Default::default()
            };
            state.set_query(query, cx)
        })
    });
    settle(cx);
    // n counts down, so the rows are reversed: 2 is now at 7, 5 at 4.
    assert_eq!(selected(&view, cx), vec![4, 7]);
    assert_eq!(ids(&view, cx), vec![RowId(6), RowId(3)], "in view order");

    // Selecting all under a filter counts the rows the filter keeps.
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let query = ViewQuery { search: "core".into(), ..Default::default() };
            state.set_query(query, cx);
            state.select_all_rows(cx);
            assert_eq!(state.row_selection_count(), 4);
            state.set_query(ViewQuery::default(), cx);
            assert_eq!(state.row_selection_count(), 10);
        })
    });
}

#[ui::test]
fn deleting_rows_takes_the_rows_ticked_and_forgets_them(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 6);
    show(&view, cx);
    press(&view, cx, Some(1), false);
    press(&view, cx, Some(4), false);
    keys(cx, "secondary-backspace");
    settle(cx);
    let (count, rows) = view.update(cx, |view, cx| {
        view.state().update(cx, |state, _| (state.row_count(), state.row_selection().clone()))
    });
    assert_eq!(count, 4);
    assert_eq!(rows, RowSelection::Only(Default::default()), "deleted rows leave the selection");
}

#[ui::test]
fn a_read_only_grid_still_ticks_rows_and_a_key_ticks_the_active_row(cx: &mut gpui::TestAppContext) {
    let mut table = table(4);
    let specs = table.specs().to_vec();
    table = {
        let mut locked =
            grid_core::Table::new(specs.into_iter().map(|s| s.read_only(true)).collect());
        for row in 0..4 {
            locked
                .push(&[Value::text(&format!("{row}")), Value::text("t"), Value::Int(row)])
                .unwrap();
        }
        locked
    };
    let (view, cx) = open_table(cx, table);
    show(&view, cx);
    press(&view, cx, Some(1), false);
    assert_eq!(selected(&view, cx), vec![1]);
    keys(cx, "down down secondary-shift-space");
    assert_eq!(selected(&view, cx), vec![1, 2]);
    keys(cx, "secondary-shift-space");
    assert_eq!(selected(&view, cx), vec![1]);
}

#[ui::test]
fn boxes_are_named_checkboxes_for_assistive_technology(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 10);
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    show(&view, cx);
    press(&view, cx, Some(0), false);
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let boxes: Vec<_> = nodes.iter().filter(|n| n.role == AccessibleRole::CheckBox).collect();
    assert_eq!(boxes[0].label, "Select all rows");
    assert_eq!(boxes[0].checked, Some(CheckState::Mixed));
    assert_eq!(boxes[1].label, "Select row 1");
    assert_eq!(boxes[1].checked, Some(CheckState::Checked));
    assert_eq!(boxes[2].checked, Some(CheckState::Empty));
    let _ = point(px(0.), px(0.));
}

fn grouped(view: &Entity<GridView>, cx: &mut VisualTestContext, expanded: grid_core::Expansion) {
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let query =
                ViewQuery { group_by: vec![ColumnId::new("team")], expanded, ..Default::default() };
            state.set_query(query, cx)
        })
    });
    settle(cx);
}

fn group_state(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize) -> CheckState {
    view.update(cx, |view, cx| view.state().update(cx, |s, _| s.group_check_state(row).unwrap()))
}

#[ui::test]
fn a_group_rows_box_selects_its_rows_and_shows_mixed(cx: &mut gpui::TestAppContext) {
    // Nine rows in three teams of three, every group open.
    let (view, cx) = open(cx, 9);
    show(&view, cx);
    grouped(&view, cx, grid_core::Expansion::All);
    assert_eq!(group_state(&view, cx, 0), CheckState::Empty);
    press(&view, cx, Some(0), false);
    assert_eq!(group_state(&view, cx, 0), CheckState::Checked);
    assert_eq!(selected(&view, cx), vec![1, 2, 3], "the group's three rows");
    assert_eq!(
        view.read_with(cx, |view, _| view.drawn_row_check(Some(0))),
        Some(CheckState::Checked)
    );
    // One of its rows unticked: mixed; the group's box then selects all.
    press(&view, cx, Some(2), false);
    assert_eq!(group_state(&view, cx, 0), CheckState::Mixed);
    assert_eq!(
        view.read_with(cx, |view, _| view.drawn_row_check(Some(0))),
        Some(CheckState::Mixed)
    );
    press(&view, cx, Some(0), false);
    assert_eq!(selected(&view, cx), vec![1, 2, 3]);
    press(&view, cx, Some(0), false);
    assert!(selected(&view, cx).is_empty());
}

#[ui::test]
fn a_closed_groups_box_selects_the_rows_it_hides(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 9);
    show(&view, cx);
    grouped(&view, cx, grid_core::Expansion::None);
    let rows = view.update(cx, |view, cx| view.state().update(cx, |s, _| s.row_count()));
    assert_eq!(rows, 3, "three closed groups");
    press(&view, cx, Some(1), false);
    assert_eq!(group_state(&view, cx, 1), CheckState::Checked);
    let count =
        view.update(cx, |view, cx| view.state().update(cx, |s, _| s.row_selection().clone()));
    let RowSelection::Only(ids) = count else { panic!("an explicit set") };
    assert_eq!(ids.len(), 3);
    assert_eq!(group_state(&view, cx, 0), CheckState::Empty);
    assert_eq!(header(&view, cx), CheckState::Mixed, "three of nine, though hidden");
}
