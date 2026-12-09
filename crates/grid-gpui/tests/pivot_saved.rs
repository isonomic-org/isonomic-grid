// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A grid on a pivot saved and restored over the pivot laid out again:
//! its open groups by keys, its order by a figure and its columns.

extern crate ui as gpui;

mod common;

use common::{settle, text};
use grid_core::*;
use grid_gpui::{GridState, GridView, PivotTable};
use ui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};

fn sales(extra: bool) -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("region", "Region", ColumnType::Text),
        ColumnSpec::new("city", "City", ColumnType::Text),
        ColumnSpec::new("year", "Year", ColumnType::Int),
        ColumnSpec::new("amount", "Amount", ColumnType::Int),
    ]);
    let mut rows =
        vec![("a", "x", 2024, 1), ("a", "y", 2025, 2), ("b", "z", 2024, 4), ("a", "x", 2025, 8)];
    if extra {
        // A region that sorts first, so every row after it has another ID.
        rows.push(("0", "w", 2024, 16));
    }
    for (region, city, year, amount) in rows {
        table
            .push(&[Value::text(region), Value::text(city), Value::Int(year), Value::Int(amount)])
            .unwrap();
    }
    table
}

fn by_place() -> ViewQuery {
    let spec = PivotSpec {
        rows: vec![PivotField::new("region"), PivotField::new("city")],
        columns: vec![PivotField::new("year")],
        values: vec![Aggregate { column: ColumnId::new("amount"), function: AggregateFn::Sum }],
        totals: PivotTotals::default(),
        row_order: None,
    };
    ViewQuery { pivot: Some(spec), ..ViewQuery::default() }
}

fn show(pivot: PivotTable, cx: &mut TestAppContext) -> (Entity<GridView>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let (view, cx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| GridState::from_pivot(&pivot, cx));
        let view = GridView::new(state, cx);
        window.focus(&view.focus_handle(cx), cx);
        view
    });
    settle(cx);
    (view, cx)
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

/// Each shown row's keys, as drawn.
fn rows(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<String> {
    let count = with(view, cx, |state, _| state.result().rows.len());
    (0..count).map(|row| format!("{}|{}", text(view, cx, row, 0), text(view, cx, row, 1))).collect()
}

#[ui::test]
fn open_groups_order_and_columns_survive_the_pivot_laid_out_again(cx: &mut TestAppContext) {
    let pivot = PivotTable::new(&sales(false), &by_place()).unwrap();
    let (view, cx) = show(pivot, cx);
    // Close b, order by 2024 downwards, move 2025 before 2024 and
    // widen it, hide the grand total.
    let b = with(&view, cx, |state, _| {
        (0..6).find(|row| state.pivot_path(*row) == Some(vec![Value::text("b")])).unwrap()
    });
    with(&view, cx, |state, cx| state.toggle_group(b, cx));
    with(&view, cx, |state, cx| state.sort(2, Some(Direction::Descending), cx));
    with(&view, cx, |state, cx| state.move_column(3, 2, cx));
    with(&view, cx, |state, cx| state.hide_column(4, cx));
    let saved = with(&view, cx, |state, _| state.view_state());
    let query = with(&view, cx, |state, _| state.pivot_query()).unwrap();
    assert_eq!(saved.query.expanded, Expansion::AllExcept(vec![vec![Value::text("b")]]));
    assert_eq!(query.expanded, saved.query.expanded);
    assert!(query.pivot.is_some());
    let before = rows(&view, cx);
    assert_eq!(before, ["▸ b|", "▾ a|", "a|x", "a|y", "   Total|"]);

    // The data changes; the host lays the pivot out again from the
    // saved query and restores the saved view over it.
    let again = PivotTable::new(&sales(true), &query).unwrap();
    let (restored, cx) = show(again, cx);
    let skipped = with(&restored, cx, |state, cx| state.set_view_state(&saved, cx));
    assert!(skipped.is_empty(), "{skipped:?}");
    // 0 has the most in 2024; b stays closed; a open under it.
    assert_eq!(rows(&restored, cx), ["▾ 0|", "0|w", "▸ b|", "▾ a|", "a|x", "a|y", "   Total|"]);
    let shown = with(&restored, cx, |state, _| state.shown_columns());
    assert_eq!(shown, saved.columns.iter().map(|c| c.column.clone()).collect::<Vec<_>>());
    let widths = with(&restored, cx, |state, _| state.widths().to_vec());
    assert_eq!(widths, saved.columns.iter().map(|c| c.width).collect::<Vec<_>>());
    let order = with(&restored, cx, |state, _| state.pivot_order()).unwrap();
    assert_eq!((order.0.path, order.1), (vec![Value::Int(2024)], Direction::Descending));
    // Saved again, the view is the same.
    let resaved = with(&restored, cx, |state, _| state.view_state());
    assert_eq!(resaved.query.expanded, saved.query.expanded);
    assert_eq!(resaved.columns, saved.columns);
    assert_eq!(resaved.query.sort, saved.query.sort);
}

#[ui::test]
fn a_saved_view_with_every_group_closed_restores_closed(cx: &mut TestAppContext) {
    let pivot = PivotTable::new(&sales(false), &by_place()).unwrap();
    let (view, cx) = show(pivot, cx);
    let mut saved = with(&view, cx, |state, _| state.view_state());
    saved.query.expanded = Expansion::None;
    with(&view, cx, |state, cx| drop(state.set_view_state(&saved, cx)));
    assert_eq!(rows(&view, cx), ["▸ a|", "▸ b|", "   Total|"]);
    let expanded = with(&view, cx, |state, _| state.pivot_expanded()).unwrap();
    let closed = vec![vec![Value::text("a")], vec![Value::text("b")]];
    assert_eq!(expanded, Expansion::AllExcept(closed));
}

#[ui::test]
fn a_flattened_and_grouped_pivot_grid_keeps_its_own_expansion(cx: &mut TestAppContext) {
    let pivot = PivotTable::new(&sales(false), &by_place()).unwrap();
    let (view, cx) = show(pivot, cx);
    with(&view, cx, |state, cx| state.set_tree(None, cx));
    let closed = Expansion::AllExcept(vec![vec![Value::text("a")]]);
    with(&view, cx, |state, cx| {
        let query = ViewQuery {
            group_by: vec![ColumnId::new("pivot-row:0")],
            expanded: closed.clone(),
            ..state.query().clone()
        };
        state.set_query(query, cx);
    });
    let saved = with(&view, cx, |state, _| state.view_state());
    assert_eq!(saved.query.expanded, closed);
    with(&view, cx, |state, cx| drop(state.set_view_state(&saved, cx)));
    assert_eq!(with(&view, cx, |state, _| state.query().expanded.clone()), closed);
    // The pivot's own query keeps the pivot's expansion.
    let query = with(&view, cx, |state, _| state.pivot_query()).unwrap();
    assert_eq!(query.expanded, Expansion::All);
}

#[ui::test]
fn the_active_cell_stays_on_its_group_over_the_pivot_laid_out_again(cx: &mut TestAppContext) {
    let pivot = PivotTable::new(&sales(false), &by_place()).unwrap();
    let (view, cx) = show(pivot, cx);
    let find = |view: &Entity<GridView>, cx: &mut VisualTestContext, path: Vec<Value>| {
        with(view, cx, |state, _| {
            let rows = state.result().rows.len();
            (0..rows).find(|row| state.pivot_path(*row).as_ref() == Some(&path))
        })
    };
    let x = vec![Value::text("a"), Value::text("x")];
    let at = find(&view, cx, x.clone()).unwrap();
    with(&view, cx, |state, cx| {
        state.click(grid_interact::Cell { row: at, column: 3 }, false, false, cx)
    });
    let saved = with(&view, cx, |state, _| state.view_state());
    assert_eq!(saved.active_pivot_row, Some(PivotRowRef::Group(x.clone())));
    let query = with(&view, cx, |state, _| state.pivot_query()).unwrap();

    // Laid out again over data with a region first: every row's ID moves.
    let again = PivotTable::new(&sales(true), &query).unwrap();
    let (restored, cx) = show(again, cx);
    let skipped = with(&restored, cx, |state, cx| state.set_view_state(&saved, cx));
    assert!(skipped.is_empty(), "{skipped:?}");
    let active = with(&restored, cx, |state, _| state.selection().active);
    assert_eq!(with(&restored, cx, |state, _| state.pivot_path(active.row)), Some(x));
    assert_eq!(active.column, 3);

    // The row of totals is found as such; a group gone is said.
    let mut totals = saved.clone();
    totals.active_pivot_row = Some(PivotRowRef::Totals);
    drop(with(&restored, cx, |state, cx| state.set_view_state(&totals, cx)));
    let active = with(&restored, cx, |state, _| state.selection().active);
    assert_eq!(text(&restored, cx, active.row, 0), "   Total");
    let mut gone = saved;
    gone.active_pivot_row = Some(PivotRowRef::Group(vec![Value::text("q")]));
    let skipped = with(&restored, cx, |state, cx| state.set_view_state(&gone, cx));
    assert_eq!(skipped, [Skipped::Active]);
}
