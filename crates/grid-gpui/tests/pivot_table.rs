// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A pivot laid out as a read-only table and shown in a grid.

extern crate ui as gpui;

mod common;

use common::{open_table, settle};
use grid_core::*;
use grid_gpui::PivotTable;
use grid_query::execute;
use ui::TestAppContext;

fn col(id: &str) -> ColumnId {
    ColumnId::new(id)
}

fn sales() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("region", "Region", ColumnType::Text),
        ColumnSpec::new("year", "Year", ColumnType::Int),
        ColumnSpec::new("amount", "Amount", ColumnType::Int),
    ]);
    let rows = [("b", 2024, 1), ("a", 2025, 2), ("a", 2024, 4), ("b", 2025, 8), ("a", 2025, 16)];
    for (region, year, amount) in rows {
        table.push(&[Value::text(region), Value::Int(year), Value::Int(amount)]).unwrap();
    }
    table
}

fn by_region_and_year(values: Vec<Aggregate>) -> ViewQuery {
    let spec = PivotSpec {
        rows: vec![PivotField::new("region")],
        columns: vec![PivotField::new("year")],
        values,
        totals: PivotTotals::default(),
        row_order: None,
    };
    ViewQuery { pivot: Some(spec), ..ViewQuery::default() }
}

fn sum() -> Aggregate {
    Aggregate { column: col("amount"), function: AggregateFn::Sum }
}

#[test]
fn the_table_has_a_column_of_keys_then_one_per_column_made() {
    let source = sales();
    let laid = PivotTable::new(&source, &by_region_and_year(vec![sum()])).unwrap();
    let titles: Vec<&str> = laid.table.specs().iter().map(|spec| spec.title.as_str()).collect();
    assert_eq!(titles, ["Region", "2024", "2025", "Total"]);
    assert!(laid.table.specs().iter().all(|spec| !spec.editable));
    let row = |at: usize| laid.table.row(at);
    assert_eq!(row(0), [Value::text("a"), Value::Int(4), Value::Int(18), Value::Int(22)]);
    assert_eq!(row(1), [Value::text("b"), Value::Int(1), Value::Int(8), Value::Int(9)]);
    assert_eq!(row(2), [Value::text("Total"), Value::Int(5), Value::Int(26), Value::Int(31)]);
    assert_eq!(laid.table.len(), 3);
}

#[test]
fn several_figures_are_named_and_counts_are_whole_numbers() {
    let source = sales();
    let count = Aggregate { column: col("amount"), function: AggregateFn::Count };
    let laid = PivotTable::new(&source, &by_region_and_year(vec![sum(), count])).unwrap();
    let titles: Vec<&str> = laid.table.specs().iter().map(|spec| spec.title.as_str()).collect();
    assert_eq!(titles[1..3], ["2024 · Sum of Amount", "2024 · Count of Amount"]);
    assert_eq!(laid.table.specs()[2].ty, ColumnType::Int);
}

#[test]
fn a_cell_drills_through_to_the_rows_that_make_it() {
    let source = sales();
    let laid = PivotTable::new(&source, &by_region_and_year(vec![sum()])).unwrap();
    // Row "a", column 2025: two rows, 2 and 16.
    let drill = laid.drill_through(0, 2).unwrap();
    let rows = execute(&source, &drill).unwrap();
    assert_eq!(rows.matched, 2);
    // The total row's grand total drills to every row.
    let all = laid.drill_through(2, 3).unwrap();
    assert_eq!(execute(&source, &all).unwrap().matched, 5);
    // A column of keys has no cell to drill into.
    assert!(laid.drill_through(0, 0).is_none());
}

#[ui::test]
fn the_pivot_shows_in_a_grid_and_takes_no_edits(cx: &mut TestAppContext) {
    let laid = PivotTable::new(&sales(), &by_region_and_year(vec![sum()])).unwrap();
    let (view, cx) = open_table(cx, laid.table);
    let texts = view.update(cx, |view, cx| {
        view.state()
            .update(cx, |state, _| (0..4).map(|c| state.cell_text(0, c)).collect::<Vec<_>>())
    });
    assert_eq!(texts, ["a", "4", "18", "22"]);
    let read_only =
        view.update(cx, |view, cx| view.state().update(cx, |state, _| state.is_read_only()));
    assert!(read_only);
    settle(cx);
}

#[test]
fn a_largest_choice_shows_its_label_and_an_average_keeps_the_format() {
    let mut source = Table::new(vec![
        ColumnSpec::new("region", "Region", ColumnType::Text),
        ColumnSpec::new("status", "Status", ColumnType::Choice).choices(&["Open", "Closed"]),
        ColumnSpec::new("amount", "Amount", ColumnType::Int)
            .format(Format::Currency { symbol: "$".into(), decimals: 2 }),
    ]);
    for (region, status, amount) in [("a", 0u32, 1i64), ("a", 1, 2), ("b", 0, 4)] {
        source.push(&[Value::text(region), Value::Choice(status), Value::Int(amount)]).unwrap();
    }
    let values = vec![
        Aggregate { column: col("status"), function: AggregateFn::Max },
        Aggregate { column: col("amount"), function: AggregateFn::Average },
    ];
    let spec = PivotSpec {
        rows: vec![PivotField::new("region")],
        columns: Vec::new(),
        values,
        totals: PivotTotals::default(),
        row_order: None,
    };
    let laid =
        PivotTable::new(&source, &ViewQuery { pivot: Some(spec), ..ViewQuery::default() }).unwrap();
    let status = &laid.table.specs()[1];
    assert_eq!(grid_formats::display_value(&laid.table.get(0, 1), status), "Closed");
    let average = &laid.table.specs()[2];
    assert_eq!(average.format, Format::Currency { symbol: "$".into(), decimals: 2 });
    assert_eq!(laid.table.get(0, 2), Value::Float(1.5));
}

#[ui::test]
fn a_paged_source_is_asked_for_the_pivot(cx: &mut TestAppContext) {
    use std::cell::RefCell;
    use std::rc::Rc;

    use grid_gpui::{GridState, GridView};
    use grid_query::{DelayedSource, MemorySource, PagedConfig};
    use ui::{AppContext as _, Focusable as _};

    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let source = DelayedSource::new(MemorySource::new(sales()), 40);
    let boxed: Box<dyn PagedSource> = Box::new(source.clone());
    let (view, cx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| GridState::paged_with(boxed, PagedConfig::default(), cx));
        let view = GridView::new(state, cx);
        window.focus(&view.focus_handle(cx), cx);
        view
    });
    settle(cx);
    let laid = Rc::new(RefCell::new(None));
    let into = laid.clone();
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.pivot_table_with(by_region_and_year(vec![sum()]), cx, move |table, _| {
                *into.borrow_mut() = Some(table);
            });
        })
    });
    assert!(laid.borrow().is_none(), "the source answers later");
    for _ in 0..20 {
        source.advance(40);
        let now = source.now();
        view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.poll_source(now, cx)));
    }
    let table = laid.borrow_mut().take().expect("the pivot came").unwrap();
    let local = PivotTable::new(&sales(), &by_region_and_year(vec![sum()])).unwrap();
    assert_eq!(table.result, local.result);
    assert_eq!(table.table.row(0), local.table.row(0));
}

#[test]
fn a_pivot_of_another_shape_than_asked_is_refused_not_indexed() {
    let source = sales();
    let query = by_region_and_year(vec![sum()]);
    let good = PivotTable::new(&source, &query).unwrap().result;
    let mut wide = good.clone();
    wide.rows[0].cells.push(Value::Int(1));
    let mut totals = good.clone();
    totals.totals.push(Value::Int(1));
    let mut figure = good.clone();
    figure.columns[0].value = 5;
    for bad in [wide, totals, figure] {
        let laid = PivotTable::from_result(source.specs(), &query, bad);
        assert!(matches!(laid, Err(SourceError::Failed(_))));
    }
}

#[test]
fn a_pivot_whose_header_is_deeper_than_its_fields_is_refused() {
    let source = sales();
    let query = by_region_and_year(vec![sum()]);
    let good = PivotTable::new(&source, &query).unwrap().result;
    let deep = grid_core::PivotResult::new(
        good.columns.clone(),
        good.rows.clone(),
        good.totals.clone(),
        good.matched,
        usize::MAX,
    );
    let laid = PivotTable::from_result(source.specs(), &query, deep);
    assert!(matches!(laid, Err(SourceError::Failed(_))));
}
