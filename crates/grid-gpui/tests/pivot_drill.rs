// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A pivot's figure opened in a grid drills through: the grid tells the
//! host the figure's row and column keys and the query of its rows.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{keys, settle};
use grid_core::*;
use grid_gpui::{DrillThrough, GridEvent, GridState, GridView, PivotTable};
use grid_query::execute;
use ui::{
    AppContext as _, Entity, Focusable as _, MouseButton, MouseDownEvent, MouseUpEvent,
    TestAppContext, VisualTestContext,
};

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
    };
    // The pivot reads only the rows over 1.
    let filter =
        Filter::Is { column: ColumnId::new("amount"), compare: Compare::Gt, value: Value::Int(1) };
    ViewQuery { pivot: Some(spec), filter: Some(filter), ..ViewQuery::default() }
}

type Seen = Rc<RefCell<Vec<DrillThrough>>>;

fn show(
    state: impl FnOnce(&mut ui::Context<GridState>) -> GridState + 'static,
    cx: &mut TestAppContext,
) -> (Entity<GridView>, Seen, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let (view, cx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(state);
        let view = GridView::new(state, cx);
        window.focus(&view.focus_handle(cx), cx);
        view
    });
    settle(cx);
    let seen: Seen = Rc::default();
    let into = seen.clone();
    let state = view.read_with(cx, |view, _| view.state().clone());
    cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &GridEvent, _| {
            if let GridEvent::DrillThrough(drill) = event {
                into.borrow_mut().push((**drill).clone());
            }
        })
        .detach()
    });
    (view, seen, cx)
}

fn on_pivot(cx: &mut TestAppContext) -> (Entity<GridView>, Seen, &mut VisualTestContext) {
    let pivot = PivotTable::new(&sales(), &by_place()).unwrap();
    show(move |cx| GridState::from_pivot(&pivot, cx), cx)
}

/// The source's rows the query keeps, by their amounts.
fn amounts(query: &ViewQuery) -> Vec<Value> {
    let source = sales();
    let result = execute(&source, query).unwrap();
    let amount = source.column_index(&ColumnId::new("amount")).unwrap();
    result
        .rows
        .iter()
        .filter_map(|row| match row {
            grid_query::ViewRow::Data { row, .. } => Some(source.get(*row as usize, amount)),
            grid_query::ViewRow::Group { .. } => None,
        })
        .collect()
}

#[ui::test]
fn enter_on_a_figure_tells_its_keys_and_the_query_of_its_rows(cx: &mut TestAppContext) {
    let (view, seen, cx) = on_pivot(cx);
    // Row 1 is a/x; column 3 is 2025.
    keys(cx, "down right right right enter");
    let drills = seen.borrow().clone();
    assert_eq!(drills.len(), 1);
    let drill = &drills[0];
    assert_eq!(drill.rows, [Value::text("a"), Value::text("x")]);
    assert_eq!(drill.column.path, [Value::Int(2025)]);
    assert_eq!(drill.column.value, 0);
    assert!(drill.query.pivot.is_none());
    assert_eq!(amounts(&drill.query), [Value::Int(8)]);
    // No editor opens on the figure.
    assert!(view.read_with(cx, |view, cx| view.state().read(cx).editing().is_none()));
}

#[ui::test]
fn a_double_click_on_the_grand_total_drills_to_every_row_kept(cx: &mut TestAppContext) {
    let (view, seen, cx) = on_pivot(cx);
    // The last row holds the totals, the column after the years the
    // grand total; the pivot's filter keeps three rows.
    let rows = view.update(cx, |view, cx| view.state().update(cx, |s, _| s.result().rows.len()));
    let bounds = view.read_with(cx, |view, _| view.cell_bounds(rows - 1, 4)).unwrap();
    for clicks in 1..=2 {
        let at = bounds.center();
        let button = MouseButton::Left;
        cx.simulate_event(MouseDownEvent {
            position: at,
            button,
            click_count: clicks,
            ..Default::default()
        });
        cx.simulate_event(MouseUpEvent {
            position: at,
            button,
            click_count: clicks,
            ..Default::default()
        });
    }
    settle(cx);
    let drills = seen.borrow().clone();
    let drill = drills.last().expect("a drill-through");
    assert!(drill.rows.is_empty() && drill.column.path.is_empty());
    let mut kept = amounts(&drill.query);
    kept.sort_by_key(|value| match value {
        Value::Int(n) => *n,
        _ => 0,
    });
    assert_eq!(kept, [Value::Int(2), Value::Int(4), Value::Int(8)]);
}

#[ui::test]
fn keys_and_typing_do_not_drill(cx: &mut TestAppContext) {
    let (_view, seen, cx) = on_pivot(cx);
    // A column of keys.
    keys(cx, "enter f2");
    // Typing on a figure.
    keys(cx, "right right 7");
    assert!(seen.borrow().is_empty());
}

#[ui::test]
fn a_grid_not_on_a_pivot_never_drills(cx: &mut TestAppContext) {
    let (view, seen, cx) = show(|cx| GridState::new(sales(), cx), cx);
    keys(cx, "right right right enter");
    assert!(seen.borrow().is_empty());
    assert!(
        view.update(cx, |view, cx| view.state().update(cx, |s, _| s.drill_through(0, 3))).is_none()
    );
    assert!(view.read_with(cx, |view, cx| view.state().read(cx).editing().is_some()));
}
