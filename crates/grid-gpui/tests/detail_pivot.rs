// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Detail bands on a pivot's rows: a row whose own tree arrow is in a
//! later column keeps the detail arrow's whole press area, and says it
//! is expanded by its tree, not its band.

extern crate ui as gpui;

mod common;

use common::settle;
use grid_core::*;
use grid_gpui::{GridState, GridView, PivotTable};
use ui::{AppContext as _, Focusable as _, IntoElement as _, Modifiers, TestAppContext, point, px};

fn sales() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("region", "Region", ColumnType::Text),
        ColumnSpec::new("city", "City", ColumnType::Text),
        ColumnSpec::new("year", "Year", ColumnType::Int),
        ColumnSpec::new("amount", "Amount", ColumnType::Int),
    ]);
    for (region, city, year, amount) in
        [("a", "x", 2024, 1), ("a", "x", 2025, 2), ("b", "z", 2024, 4)]
    {
        table
            .push(&[Value::text(region), Value::text(city), Value::Int(year), Value::Int(amount)])
            .unwrap();
    }
    table
}

#[ui::test]
fn a_pivot_row_deeper_in_keeps_the_detail_arrow_and_its_tree_state(cx: &mut TestAppContext) {
    let spec = PivotSpec {
        rows: vec![PivotField::new("region"), PivotField::new("city"), PivotField::new("year")],
        columns: vec![],
        values: vec![Aggregate { column: ColumnId::new("amount"), function: AggregateFn::Sum }],
        totals: PivotTotals::default(),
        row_order: None,
    };
    let query = ViewQuery { pivot: Some(spec), expanded: Expansion::All, ..ViewQuery::default() };
    let pivot = PivotTable::new(&sales(), &query).unwrap();
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let (view, cx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| GridState::from_pivot(&pivot, cx));
        let mut view = GridView::new(state, cx);
        view.set_detail(|_, _, _| ui::div().into_any_element());
        window.focus(&view.focus_handle(cx), cx);
        view
    });
    settle(cx);
    let with = |cx: &mut ui::VisualTestContext, f: &dyn Fn(&mut GridState) -> bool| {
        view.update(cx, |view, cx| view.state().update(cx, |state, _| f(state)))
    };
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.set_detail_rems(Some(3.0), cx));
        view.describe_for_assistive_technology(true, cx)
    });
    settle(cx);
    // Row 0 is region a, row 1 its city x (with years under it).
    assert!(with(cx, &|state| state.tree_node(1).is_some()));
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let first = nodes.iter().find(|node| node.row == Some(1) && node.column == 0).unwrap();
    assert_eq!(first.expanded, None, "the tree is the city's column's to tell");
    assert_eq!(first.details, Some(false));
    let city = nodes.iter().find(|node| node.row == Some(1) && node.column == 1).unwrap();
    assert_eq!(city.expanded, Some(true));
    // A press past where a tree's arrow would start, is still
    // the detail arrow's on this row.
    let cell = view.read_with(cx, |view, _| view.cell_bounds(1, 0)).unwrap();
    cx.simulate_click(cell.origin + point(px(23.), px(4.)), Modifiers::none());
    settle(cx);
    let id =
        view.update(cx, |view, cx| view.state().update(cx, |state, _| state.row_id(1))).unwrap();
    assert!(view.read_with(cx, |view, cx| view.state().read(cx).is_detail_open(id)));
}
