// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A pivot's row groups in a grid: shown as a tree under the row of the
//! next field out, opened and closed there, and the grid's expansion
//! given back by path of keys to lay the pivot out again with.

extern crate ui as gpui;

mod common;

use common::{keys, settle, text};
use grid_core::*;
use grid_gpui::{GridState, GridView, PivotTable};
use ui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};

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

fn by_place(expanded: Expansion) -> ViewQuery {
    let spec = PivotSpec {
        rows: vec![PivotField::new("region"), PivotField::new("city")],
        columns: vec![PivotField::new("year")],
        values: vec![Aggregate { column: ColumnId::new("amount"), function: AggregateFn::Sum }],
        totals: PivotTotals::default(),
        row_order: None,
    };
    ViewQuery { pivot: Some(spec), expanded, ..ViewQuery::default() }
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
    view.update(cx, |view, cx| view.state().update(cx, f))
}

/// Each shown row's two columns of keys, as drawn.
fn keys_shown(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<(String, String)> {
    let rows = with(view, cx, |state, _| state.result().rows.len());
    (0..rows).map(|row| (text(view, cx, row, 0), text(view, cx, row, 1))).collect()
}

fn pairs(rows: &[(&str, &str)]) -> Vec<(String, String)> {
    rows.iter().map(|(a, b)| ((*a).to_owned(), (*b).to_owned())).collect()
}

#[ui::test]
fn row_groups_open_and_close_with_the_arrow_in_their_keys_column(cx: &mut TestAppContext) {
    let pivot = PivotTable::new(&sales(), &by_place(Expansion::All)).unwrap();
    let (view, cx) = show(pivot, cx);
    let open =
        pairs(&[("▾ a", ""), ("a", "x"), ("a", "y"), ("▾ b", ""), ("b", "z"), ("   Total", "")]);
    assert_eq!(keys_shown(&view, cx), open);
    // The column of parents is not shown: two of keys, three of sums.
    let titles: Vec<String> =
        with(&view, cx, |state, _| (0..6).map(|column| state.header_text(column)).collect());
    assert_eq!(titles, ["Region", "City", "2024", "2025", "Total", ""]);
    with(&view, cx, |state, cx| state.toggle_group(0, cx));
    settle(cx);
    let closed = pairs(&[("▸ a", ""), ("▾ b", ""), ("b", "z"), ("   Total", "")]);
    assert_eq!(keys_shown(&view, cx), closed);
    assert_eq!(text(&view, cx, 0, 4), "11", "a closed group keeps its figures");
    assert_eq!(with(&view, cx, |state, _| state.pivot_path(1)), Some(vec![Value::text("b")]));
    assert_eq!(with(&view, cx, |state, _| state.pivot_path(3)), None, "the row of totals");
    let expanded = with(&view, cx, |state, _| state.pivot_expanded());
    assert_eq!(expanded, Some(Expansion::AllExcept(vec![vec![Value::text("a")]])));
    with(&view, cx, |state, cx| state.toggle_group(0, cx));
    settle(cx);
    assert_eq!(keys_shown(&view, cx), open);
    assert_eq!(with(&view, cx, |state, _| state.pivot_expanded()), Some(Expansion::All));
}

#[ui::test]
fn a_grid_starts_with_the_groups_the_query_closes_and_opens_them(cx: &mut TestAppContext) {
    let pivot = PivotTable::new(&sales(), &by_place(Expansion::None)).unwrap();
    assert_eq!(pivot.table.len(), 6, "every row group is laid out");
    let (view, cx) = show(pivot, cx);
    assert_eq!(keys_shown(&view, cx), pairs(&[("▸ a", ""), ("▸ b", ""), ("   Total", "")]));
    // Alt+Right opens the active row, the second.
    keys(cx, "down alt-right");
    let shown = pairs(&[("▸ a", ""), ("▾ b", ""), ("b", "z"), ("   Total", "")]);
    assert_eq!(keys_shown(&view, cx), shown);
    // The grid's expansion lays the pivot out again as it is shown.
    let expanded = with(&view, cx, |state, _| state.pivot_expanded()).unwrap();
    assert_eq!(expanded, Expansion::AllExcept(vec![vec![Value::text("a")]]));
    let again = PivotTable::new(&sales(), &by_place(expanded)).unwrap();
    let (again, cx) = show(again, cx);
    assert_eq!(keys_shown(&again, cx), shown);
}

#[ui::test]
fn a_press_on_the_arrow_closes_a_group_and_assistive_technology_hears_it(cx: &mut TestAppContext) {
    let pivot = PivotTable::new(&sales(), &by_place(Expansion::All)).unwrap();
    let (view, cx) = show(pivot, cx);
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    settle(cx);
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let at = |row, column| {
        nodes.iter().find(|node| node.row == Some(row) && node.column == column).unwrap().expanded
    };
    assert_eq!((at(0, 0), at(0, 1), at(1, 0), at(1, 1)), (Some(true), None, None, None));
    common::click(&view, cx, 3, 0, ui::Modifiers::default());
    assert_eq!(text(&view, cx, 3, 0), "▸ b");
    assert_eq!(text(&view, cx, 4, 0), "   Total");
    // A press past the arrow selects and leaves the group.
    let bounds = view.read_with(cx, |view, _| view.cell_bounds(0, 2)).unwrap();
    cx.simulate_click(bounds.center(), ui::Modifiers::default());
    settle(cx);
    assert_eq!(text(&view, cx, 0, 0), "▾ a");
}

#[ui::test]
fn a_paged_source_gives_every_row_group_to_open(cx: &mut TestAppContext) {
    use std::cell::RefCell;
    use std::rc::Rc;

    use grid_query::{DelayedSource, MemorySource, PagedConfig};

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
    with(&view, cx, |state, cx| {
        state.pivot_table_with(by_place(Expansion::None), cx, move |table, _| {
            *into.borrow_mut() = Some(table);
        });
    });
    for _ in 0..20 {
        source.advance(40);
        let now = source.now();
        with(&view, cx, |state, cx| state.poll_source(now, cx));
    }
    let pivot = laid.borrow_mut().take().expect("the pivot came").unwrap();
    let local = PivotTable::new(&sales(), &by_place(Expansion::None)).unwrap();
    assert_eq!(pivot.result, local.result);
    assert_eq!(pivot.table.len(), 6);
    let (shown, cx) = show(pivot, cx);
    assert_eq!(keys_shown(&shown, cx), pairs(&[("▸ a", ""), ("▸ b", ""), ("   Total", "")]));
}

fn three_deep() -> (Table, ViewQuery) {
    let mut table = Table::new(vec![
        ColumnSpec::new("region", "Region", ColumnType::Text),
        ColumnSpec::new("city", "City", ColumnType::Text),
        ColumnSpec::new("shop", "Shop", ColumnType::Int),
        ColumnSpec::new("amount", "Amount", ColumnType::Int),
    ]);
    for (region, city, shop) in [("a", "x", 1), ("a", "x", 2), ("a", "y", 3)] {
        table
            .push(&[Value::text(region), Value::text(city), Value::Int(shop), Value::Int(shop)])
            .unwrap();
    }
    let spec = PivotSpec {
        rows: vec![PivotField::new("region"), PivotField::new("city"), PivotField::new("shop")],
        columns: Vec::new(),
        values: vec![Aggregate { column: ColumnId::new("amount"), function: AggregateFn::Sum }],
        totals: PivotTotals::default(),
        row_order: None,
    };
    (table, ViewQuery { pivot: Some(spec), ..ViewQuery::default() })
}

#[ui::test]
fn a_group_of_the_second_field_has_its_arrow_in_its_own_column(cx: &mut TestAppContext) {
    let (table, query) = three_deep();
    let (view, cx) = show(PivotTable::new(&table, &query).unwrap(), cx);
    // a, a/x, a/x/1, a/x/2, a/y, a/y/3, Total.
    assert_eq!(text(&view, cx, 1, 1), "▾ x");
    assert_eq!(text(&view, cx, 1, 0), "a");
    assert_eq!(text(&view, cx, 2, 2), "1");
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    settle(cx);
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let at = |row, column| {
        nodes.iter().find(|node| node.row == Some(row) && node.column == column).unwrap().expanded
    };
    assert_eq!((at(1, 0), at(1, 1), at(2, 2)), (None, Some(true), None));
    with(&view, cx, |state, cx| state.toggle_group(1, cx));
    settle(cx);
    assert_eq!(text(&view, cx, 1, 1), "▸ x");
    assert_eq!(text(&view, cx, 2, 1), "▾ y");
    let x = vec![Value::text("a"), Value::text("x")];
    assert_eq!(
        with(&view, cx, |state, _| state.pivot_expanded()),
        Some(Expansion::AllExcept(vec![x]))
    );
    // The column of parents is never offered.
    assert!(with(&view, cx, |state, _| state.hidden_columns()).is_empty());
    with(&view, cx, |state, cx| state.show_column(&ColumnId::new(grid_gpui::PIVOT_PARENT), 0, cx));
    assert_eq!(text(&view, cx, 0, 0), "▾ a");
    // A saved view naming it, or naming no column known, leaves it out.
    let mut saved = with(&view, cx, |state, _| state.view_state());
    saved.columns.retain(|layout| layout.column.as_str() == "pivot-row:0");
    saved.columns.push(ColumnLayout { column: ColumnId::new(grid_gpui::PIVOT_PARENT), width: 8.0 });
    with(&view, cx, |state, cx| state.set_view_state(&saved, cx));
    assert!(with(&view, cx, |state, _| state.hidden_columns()).len() == 3);
    saved.columns = vec![ColumnLayout { column: ColumnId::new("gone"), width: 8.0 }];
    with(&view, cx, |state, cx| state.set_view_state(&saved, cx));
    assert!(with(&view, cx, |state, _| state.hidden_columns()).is_empty());
    // Shown flat, the grid gives no expansion of the pivot.
    with(&view, cx, |state, cx| state.set_tree(None, cx));
    assert_eq!(with(&view, cx, |state, _| state.pivot_expanded()), None);
}

#[ui::test]
fn past_the_cell_limit_only_the_groups_shown_are_laid_out(cx: &mut TestAppContext) {
    let mut table = Table::new(vec![
        ColumnSpec::new("region", "Region", ColumnType::Int),
        ColumnSpec::new("city", "City", ColumnType::Int),
        ColumnSpec::new("day", "Day", ColumnType::Int),
    ]);
    // 5 regions of 1,000 cities over 800 days: every group would be
    // 5,006 rows of 801 columns, past the limit.
    for city in 0..5_000i64 {
        table.push(&[Value::Int(city % 5), Value::Int(city), Value::Int(city % 800)]).unwrap();
    }
    let spec = PivotSpec {
        rows: vec![PivotField::new("region"), PivotField::new("city")],
        columns: vec![PivotField::new("day")],
        values: vec![Aggregate { column: ColumnId::new("day"), function: AggregateFn::Count }],
        totals: PivotTotals::default(),
        row_order: None,
    };
    let every = ViewQuery { pivot: Some(spec), ..ViewQuery::default() };
    let refused = PivotTable::new(&table, &every).unwrap_err();
    assert_eq!(refused, SourceError::Limit("pivot cells"));
    let closed = ViewQuery { expanded: Expansion::None, ..every };
    let pivot = PivotTable::new(&table, &closed).unwrap();
    assert_eq!(pivot.table.len(), 6, "five regions and the totals");
    let (view, cx) = show(pivot, cx);
    // A group the grid was not given has no arrow and counts as closed.
    assert_eq!(text(&view, cx, 0, 0), "   0");
    assert_eq!(with(&view, cx, |state, _| state.pivot_expanded()), Some(Expansion::Only(vec![])));
}
