// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A press on a figure's title orders a pivot's row groups by that
//! figure, each under its parent, the row of totals staying last.

extern crate ui as gpui;

mod common;

use common::{settle, text};
use grid_core::*;
use grid_gpui::{GridState, GridView, PivotTable};
use ui::{AppContext as _, Entity, Focusable as _, Modifiers, TestAppContext, VisualTestContext};

fn sales() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("region", "Region", ColumnType::Text),
        ColumnSpec::new("city", "City", ColumnType::Text),
        ColumnSpec::new("year", "Year", ColumnType::Int),
        ColumnSpec::new("amount", "Amount", ColumnType::Int),
    ]);
    let rows = [("a", "x", 2024, 1), ("a", "y", 2025, 2), ("b", "z", 2024, 4), ("a", "x", 2025, 8)];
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

fn show(cx: &mut TestAppContext) -> (Entity<GridView>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let pivot = PivotTable::new(&sales(), &by_place()).unwrap();
    let (view, cx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| GridState::from_pivot(&pivot, cx));
        let view = GridView::new(state, cx);
        window.focus(&view.focus_handle(cx), cx);
        view
    });
    settle(cx);
    (view, cx)
}

/// Each shown row by its innermost key, the row of totals by "Total".
fn order(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<String> {
    let rows = view.update(cx, |view, cx| view.state().update(cx, |s, _| s.result().rows.len()));
    (0..rows)
        .map(|row| {
            let city = text(view, cx, row, 1);
            let key = if city.is_empty() { text(view, cx, row, 0) } else { city };
            key.trim_start_matches(['▾', '▸', ' ']).to_owned()
        })
        .collect()
}

fn press_title(view: &Entity<GridView>, cx: &mut VisualTestContext, column: usize) {
    let at = view.read_with(cx, |view, _| view.header_point(column)).unwrap();
    cx.simulate_click(at, Modifiers::default());
    settle(cx);
}

fn pivot_order(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
) -> Option<(Vec<Value>, Direction)> {
    view.read_with(cx, |view, cx| view.state().read(cx).pivot_order())
        .map(|(column, direction)| (column.path, direction))
}

#[ui::test]
fn a_figures_title_orders_the_groups_under_each_parent(cx: &mut TestAppContext) {
    let (view, cx) = show(cx);
    assert_eq!(order(&view, cx), ["a", "x", "y", "b", "z", "Total"]);
    // 2024: a 1, b 4; under a, x 1 and y none, which goes last.
    press_title(&view, cx, 2);
    assert_eq!(order(&view, cx), ["a", "x", "y", "b", "z", "Total"]);
    assert_eq!(pivot_order(&view, cx), Some((vec![Value::Int(2024)], Direction::Ascending)));
    press_title(&view, cx, 2);
    assert_eq!(order(&view, cx), ["b", "z", "a", "x", "y", "Total"]);
    assert_eq!(pivot_order(&view, cx), Some((vec![Value::Int(2024)], Direction::Descending)));
    // The grand total: a 11, b 4; under a, x 9 and y 2.
    press_title(&view, cx, 4);
    assert_eq!(order(&view, cx), ["b", "z", "a", "y", "x", "Total"]);
    assert_eq!(pivot_order(&view, cx), Some((Vec::new(), Direction::Ascending)));
    press_title(&view, cx, 4);
    press_title(&view, cx, 4);
    assert_eq!(order(&view, cx), ["a", "x", "y", "b", "z", "Total"]);
    assert_eq!(pivot_order(&view, cx), None);
}

#[ui::test]
fn a_sort_from_the_menu_keeps_the_totals_last_too(cx: &mut TestAppContext) {
    let (view, cx) = show(cx);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.sort(3, Some(Direction::Descending), cx))
    });
    settle(cx);
    // 2025: a 10, b none; under a, x 8 and y 2.
    assert_eq!(order(&view, cx), ["a", "x", "y", "b", "z", "Total"]);
    let header = view.update(cx, |view, cx| view.state().update(cx, |s, _| s.header_text(3)));
    assert_eq!(header, "2025 ↓");
}

#[ui::test]
fn a_sort_the_host_sets_or_a_view_restores_keeps_the_totals_last(cx: &mut TestAppContext) {
    let (view, cx) = show(cx);
    let total = PivotColumn { path: Vec::new(), value: 0 }.id();
    let down = vec![SortKey { column: total, direction: Direction::Descending }];
    // The host's own query, sorted by the grand total, biggest first.
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let query = ViewQuery { sort: down.clone(), ..state.query().clone() };
            state.set_query(query, cx);
        })
    });
    settle(cx);
    assert_eq!(order(&view, cx), ["a", "x", "y", "b", "z", "Total"]);
    // A saved view written with the figure's sort alone.
    let mut saved = view.update(cx, |view, cx| view.state().update(cx, |s, _| s.view_state()));
    saved.query.sort = down;
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| drop(s.set_view_state(&saved, cx))));
    settle(cx);
    assert_eq!(order(&view, cx), ["a", "x", "y", "b", "z", "Total"]);
    // Sorted by a key, the rows follow no figure.
    press_title(&view, cx, 0);
    assert_eq!(pivot_order(&view, cx), None);
}

#[ui::test]
fn a_pivot_ordered_by_a_figure_shows_sorted_and_gives_its_order_back(cx: &mut TestAppContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let mut query = by_place();
    let grand = PivotColumn { path: Vec::new(), value: 0 };
    if let Some(spec) = query.pivot.as_mut() {
        spec.row_order =
            Some(PivotOrder { column: grand.clone(), direction: Direction::Ascending });
    }
    let pivot = PivotTable::new(&sales(), &query).unwrap();
    let (view, cx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| GridState::from_pivot(&pivot, cx));
        let view = GridView::new(state, cx);
        window.focus(&view.focus_handle(cx), cx);
        view
    });
    settle(cx);
    // Grand totals: a 11 (x 9, y 2), b 4.
    assert_eq!(order(&view, cx), ["b", "z", "a", "y", "x", "Total"]);
    assert_eq!(pivot_order(&view, cx), Some((Vec::new(), Direction::Ascending)));
    let header = view.update(cx, |view, cx| view.state().update(cx, |s, _| s.header_text(4)));
    assert_eq!(header, "Total ↑");
    // The grid's order goes back into the pivot's query, and out of it
    // once the grid sorts by nothing.
    press_title(&view, cx, 2);
    let again = view.update(cx, |view, cx| view.state().update(cx, |s, _| s.pivot_query()));
    let order_of = |query: Option<ViewQuery>| query.and_then(|q| q.pivot).and_then(|s| s.row_order);
    let expected = PivotColumn { path: vec![Value::Int(2024)], value: 0 };
    let ordered = order_of(again).unwrap();
    assert_eq!((ordered.column, ordered.direction), (expected, Direction::Ascending));
    press_title(&view, cx, 2);
    press_title(&view, cx, 2);
    let plain = view.update(cx, |view, cx| view.state().update(cx, |s, _| s.pivot_query()));
    assert_eq!(order_of(plain), None);
}

#[ui::test]
fn the_pivot_query_orders_by_keys_once_the_grid_sorts_first_by_a_key(cx: &mut TestAppContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    // Ordered by the grand total, then sorted by the region by hand.
    let mut query = by_place();
    if let Some(spec) = query.pivot.as_mut() {
        let grand = PivotColumn { path: Vec::new(), value: 0 };
        spec.row_order = Some(PivotOrder { column: grand, direction: Direction::Descending });
        // And a second figure: the first city's name, which the pivot
        // cannot order by.
        spec.values.push(Aggregate { column: ColumnId::new("city"), function: AggregateFn::Min });
    }
    let pivot = PivotTable::new(&sales(), &query).unwrap();
    let (view, cx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| GridState::from_pivot(&pivot, cx));
        let view = GridView::new(state, cx);
        window.focus(&view.focus_handle(cx), cx);
        view
    });
    settle(cx);
    let order_of = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        let query = view.update(cx, |view, cx| view.state().update(cx, |s, _| s.pivot_query()));
        query.and_then(|q| q.pivot).and_then(|s| s.row_order)
    };
    assert!(order_of(&view, cx).is_some());
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.sort(0, Some(Direction::Descending), cx))
    });
    settle(cx);
    assert_eq!(pivot_order(&view, cx), None);
    assert_eq!(order_of(&view, cx), None, "the keys' order is the grid's");
    // Sorted by the first city's name, the grid orders by its text; the
    // pivot's query does not carry that order.
    let first_city = PivotColumn { path: Vec::new(), value: 1 }.id();
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let sort = vec![SortKey { column: first_city, direction: Direction::Ascending }];
            let query = ViewQuery { sort, ..state.query().clone() };
            state.set_query(query, cx);
        })
    });
    settle(cx);
    assert!(pivot_order(&view, cx).is_some());
    assert_eq!(order_of(&view, cx), None);
}
