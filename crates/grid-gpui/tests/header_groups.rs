// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Groups of columns drawn above their titles, in headless windows:
//! a row of the header per level, spans over the columns each group
//! holds, and a pivot's outer keys shown that way.

extern crate ui as gpui;

mod common;

use common::{open, settle};
use grid_core::*;
use grid_gpui::{ColumnGroup, GridState, GridView, PivotTable};
use ui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};

fn group(title: &str, columns: &[&str]) -> ColumnGroup {
    ColumnGroup {
        title: title.into(),
        columns: columns.iter().map(|id| ColumnId::new(id)).collect(),
    }
}

fn spans(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<(usize, String, f32)> {
    settle(cx);
    let drawn = view.read_with(cx, |view, _| view.drawn_column_groups());
    drawn
        .into_iter()
        .map(|(level, title, bounds)| (level, title, f32::from(bounds.size.width)))
        .collect()
}

#[ui::test]
fn groups_take_a_row_of_the_header_and_span_their_columns(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 20);
    let top = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| view.cell_bounds(0, 0)).unwrap().origin.y
    };
    let before = top(&view, cx);
    let width =
        |column| view.read_with(cx, |view, _| view.cell_bounds(0, column)).unwrap().size.width;
    let (name, team) = (f32::from(width(0)), f32::from(width(1)));
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.set_column_groups(vec![vec![group("Who", &["name", "team"])]], cx)
        })
    });
    let drawn = spans(&view, cx);
    assert_eq!(drawn.len(), 1);
    assert_eq!((drawn[0].0, drawn[0].1.as_str()), (0, "Who"));
    assert!((drawn[0].2 - (name + team)).abs() < 0.5, "{drawn:?}");
    // The cells start a row lower.
    assert!(top(&view, cx) > before);
}

#[ui::test]
fn a_moved_column_splits_its_groups_span(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 20);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.set_column_groups(vec![vec![group("Who", &["name", "team"])]], cx);
            state.move_column(1, 2, cx);
        })
    });
    let drawn = spans(&view, cx);
    assert_eq!(drawn.iter().filter(|span| span.1 == "Who").count(), 2, "{drawn:?}");
}

#[ui::test]
fn a_pivot_shows_its_outer_keys_above_its_titles(cx: &mut TestAppContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let mut source = Table::new(vec![
        ColumnSpec::new("year", "Year", ColumnType::Int),
        ColumnSpec::new("region", "Region", ColumnType::Text),
        ColumnSpec::new("amount", "Amount", ColumnType::Int),
    ]);
    for (year, region, amount) in [(2024, "a", 1), (2024, "b", 2), (2025, "a", 4)] {
        source.push(&[Value::Int(year), Value::text(region), Value::Int(amount)]).unwrap();
    }
    let spec = PivotSpec {
        rows: Vec::new(),
        columns: vec![PivotField::new("year"), PivotField::new("region")],
        values: vec![Aggregate { column: ColumnId::new("amount"), function: AggregateFn::Sum }],
        totals: PivotTotals::default(),
        row_order: None,
    };
    let query = ViewQuery { pivot: Some(spec), ..ViewQuery::default() };
    let pivot = PivotTable::new(&source, &query).unwrap();
    let (view, cx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| GridState::from_pivot(&pivot, cx));
        let view = GridView::new(state, cx);
        window.focus(&view.focus_handle(cx), cx);
        view
    });
    let titles = view.update(cx, |view, cx| {
        view.state().update(cx, |state, _| (0..4).map(|c| state.header_text(c)).collect::<Vec<_>>())
    });
    assert_eq!(titles, ["a", "b", "a", "Total"]);
    let drawn = spans(&view, cx);
    let level0: Vec<&str> = drawn.iter().filter(|s| s.0 == 0).map(|s| s.1.as_str()).collect();
    assert_eq!(level0, ["2024", "2025", "Total"]);
    let cells = view.update(cx, |view, cx| {
        view.state()
            .update(cx, |state, _| (0..4).map(|c| state.cell_text(0, c)).collect::<Vec<_>>())
    });
    assert_eq!(cells, ["1", "2", "4", "7"]);
}

#[ui::test]
fn a_press_on_a_title_under_groups_still_sorts(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 20);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.set_column_groups(
                vec![vec![group("Who", &["name"])], vec![group("All", &["name"])]],
                cx,
            )
        })
    });
    settle(cx);
    let point = view.read_with(cx, |view, _| view.header_point(2)).unwrap();
    let title = view.read_with(cx, |view, _| view.cell_bounds(0, 2)).unwrap().origin.y;
    assert!(point.y < title, "the point is in the titles' row, above the cells");
    let span_bottom = spans(&view, cx).len();
    assert_eq!(span_bottom, 2);
}
