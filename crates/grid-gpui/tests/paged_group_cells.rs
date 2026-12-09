// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The cells of group rows, and edits and copies in a grouped view
//! over a paged source, in headless windows.

extern crate ui as gpui;

mod common;
mod paged_support;

use std::cell::RefCell;
use std::rc::Rc;

use common::{keys, settle, table};
use grid_core::*;
use grid_gpui::GridState;
use grid_interact::Cell;
use paged_support::{open, pump, refusals, stored, with};
use ui::{AppContext as _, TestAppContext};

fn col(id: &str) -> ColumnId {
    ColumnId::new(id)
}

/// Grouped by team, every group open, with a sum and a maximum of `n`.
fn by_team() -> ViewQuery {
    let n = |function| Aggregate { column: col("n"), function };
    ViewQuery {
        group_by: vec![col("team")],
        aggregates: vec![n(AggregateFn::Sum), n(AggregateFn::Max)],
        expanded: Expansion::All,
        ..ViewQuery::default()
    }
}

#[ui::test]
fn a_group_rows_figures_show_in_the_cells_of_their_columns(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 30);
    with(&view, cx, |state, cx| state.set_query(by_team(), cx));
    pump(&source, &view, cx);
    let local = cx.update(|_, cx| cx.new(|cx| GridState::new(table(30), cx)));
    local.update(cx, |state, cx| state.set_query(by_team(), cx));
    // The first group, "apps": n is 29, 26, ... 2, ten rows.
    let sum: i64 = (0..30).filter(|at| at % 3 == 1).map(|at| 30 - at).sum();
    let want = format!("Sum {sum} · Max 29");
    let paged =
        with(&view, cx, |state, _| (0..3).map(|c| state.cell_text(0, c)).collect::<Vec<_>>());
    let table =
        local.update(cx, |state, _| (0..3).map(|c| state.cell_text(0, c)).collect::<Vec<_>>());
    assert_eq!(paged, table);
    assert!(paged[0].contains("apps") && paged[0].ends_with("(10)"), "{paged:?}");
    assert_eq!(paged[1], "");
    assert_eq!(paged[2], want);
    // A data row shows its own cells, no figures.
    let row = with(&view, cx, |state, _| state.cell_text(1, 2));
    assert_eq!(row, "29");
}

#[ui::test]
fn a_cell_edit_in_a_grouped_paged_view_is_saved(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 30);
    with(&view, cx, |state, cx| state.set_query(by_team(), cx));
    pump(&source, &view, cx);
    let refused = refusals(&view, cx);
    // Line 1 is the first row of "apps": the source's row 1.
    with(&view, cx, |state, cx| state.set_cell_text(1, 2, "999", cx)).unwrap();
    assert_eq!(with(&view, cx, |state, _| state.cell_text(1, 2)), "999");
    pump(&source, &view, cx);
    assert!(refused.borrow().is_empty(), "{:?}", refused.borrow());
    assert_eq!(stored(&source, 1, 2), Value::Int(999));
    // The figures follow the source.
    assert!(with(&view, cx, |state, _| state.cell_text(0, 2)).ends_with("Max 999"));
}

#[ui::test]
fn deleting_rows_in_a_grouped_paged_view_says_why(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 30);
    with(&view, cx, |state, cx| state.set_query(by_team(), cx));
    pump(&source, &view, cx);
    let refused = refusals(&view, cx);
    with(&view, cx, |state, cx| state.click(Cell { row: 1, column: 0 }, false, false, cx));
    with(&view, cx, |state, cx| state.delete_rows(cx));
    pump(&source, &view, cx);
    let why = refused.borrow().join("; ");
    assert!(
        why.contains("rows cannot be added, deleted or moved while a paged view is grouped"),
        "{why}"
    );
    assert_eq!(source.with(|source| source.table().len()), 30);
}

#[ui::test]
fn a_copy_of_loaded_group_rows_needs_no_fetch(cx: &mut TestAppContext) {
    let (source, view, cx) = open(cx, 30);
    with(&view, cx, |state, cx| state.set_query(by_team(), cx));
    pump(&source, &view, cx);
    with(&view, cx, |state, cx| state.click(Cell { row: 0, column: 0 }, false, false, cx));
    keys(cx, "shift-down shift-down");
    let copied = Rc::new(RefCell::new(None));
    let into = copied.clone();
    with(&view, cx, |state, cx| {
        state.copy_cells_with(cx, move |copy, _| *into.borrow_mut() = Some(copy));
    });
    settle(cx);
    let copy = copied.borrow_mut().take().expect("the copy ran at once");
    let text = copy.unwrap().export.text;
    assert!(text.contains("apps") && text.contains("row 000001"), "{text}");
}
