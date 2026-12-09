// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A pivot asked of a paged source past the cell limit: asked for every
//! row group first, then again for those the query's expansion shows.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::settle;
use grid_core::*;
use grid_gpui::{GridState, GridView, PivotTable};
use grid_query::{DelayedSource, MemorySource, PagedConfig};
use ui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};

type Laid = Rc<RefCell<Vec<Result<PivotTable, String>>>>;

/// 5 regions of 1,000 cities over 800 days: every row group, with the
/// totals, would be 5,006 rows of 801 columns, past the cell limit.
fn wide() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("region", "Region", ColumnType::Int),
        ColumnSpec::new("city", "City", ColumnType::Int),
        ColumnSpec::new("day", "Day", ColumnType::Int),
    ]);
    for city in 0..5_000i64 {
        table.push(&[Value::Int(city % 5), Value::Int(city), Value::Int(city % 800)]).unwrap();
    }
    table
}

fn by_city(expanded: Expansion) -> ViewQuery {
    let spec = PivotSpec {
        rows: vec![PivotField::new("region"), PivotField::new("city")],
        columns: vec![PivotField::new("day")],
        values: vec![Aggregate { column: ColumnId::new("day"), function: AggregateFn::Count }],
        totals: PivotTotals::default(),
        row_order: None,
    };
    ViewQuery { pivot: Some(spec), expanded, ..ViewQuery::default() }
}

fn paged(
    cx: &mut TestAppContext,
) -> (Entity<GridView>, DelayedSource<MemorySource>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let source = DelayedSource::new(MemorySource::new(wide()), 40);
    let boxed: Box<dyn PagedSource> = Box::new(source.clone());
    let (view, cx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| GridState::paged_with(boxed, PagedConfig::default(), cx));
        let view = GridView::new(state, cx);
        window.focus(&view.focus_handle(cx), cx);
        view
    });
    settle(cx);
    (view, source, cx)
}

fn ask(view: &Entity<GridView>, cx: &mut VisualTestContext, query: ViewQuery) -> Laid {
    let laid: Laid = Rc::default();
    let into = laid.clone();
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.pivot_table_with(query, cx, move |table, _| into.borrow_mut().push(table));
        })
    });
    laid
}

/// Lets the source answer one round of what it was asked.
fn answer(
    view: &Entity<GridView>,
    source: &DelayedSource<MemorySource>,
    cx: &mut VisualTestContext,
) {
    source.advance(40);
    let now = source.now();
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.poll_source(now, cx)));
}

/// The expansion of each pivot the source was asked for, in order.
fn asked(source: &DelayedSource<MemorySource>) -> Vec<Expansion> {
    source
        .started()
        .into_iter()
        .filter_map(|(_, request)| match request {
            SourceRequest::Pivot(query) => Some(query.expanded),
            _ => None,
        })
        .collect()
}

#[ui::test]
fn past_the_limit_the_source_is_asked_again_for_the_groups_shown(cx: &mut TestAppContext) {
    let (view, source, cx) = paged(cx);
    let laid = ask(&view, cx, by_city(Expansion::None));
    for _ in 0..20 {
        answer(&view, &source, cx);
    }
    assert_eq!(asked(&source), [Expansion::All, Expansion::None]);
    let mut laid = laid.borrow_mut();
    assert_eq!(laid.len(), 1, "done runs once");
    let pivot = laid.pop().unwrap().expect("the second ask is laid out");
    assert_eq!(pivot.table.len(), 6, "five regions and the totals");
    let local = PivotTable::new(&wide(), &by_city(Expansion::None)).unwrap();
    assert_eq!(pivot.result, local.result);
}

#[ui::test]
fn a_query_with_every_group_open_is_refused_at_the_limit_once(cx: &mut TestAppContext) {
    let (view, source, cx) = paged(cx);
    let laid = ask(&view, cx, by_city(Expansion::All));
    for _ in 0..20 {
        answer(&view, &source, cx);
    }
    assert_eq!(asked(&source), [Expansion::All]);
    let laid = laid.borrow();
    assert_eq!(laid.len(), 1);
    let refused = laid[0].as_ref().unwrap_err();
    assert!(refused.contains("pivot cells"), "{refused}");
}

#[ui::test]
fn a_newer_pivot_takes_the_place_of_one_asked_again(cx: &mut TestAppContext) {
    let (view, source, cx) = paged(cx);
    let older = ask(&view, cx, by_city(Expansion::None));
    for _ in 0..20 {
        if asked(&source).len() == 2 {
            break;
        }
        answer(&view, &source, cx);
    }
    assert_eq!(asked(&source).len(), 2, "asked again");
    assert!(older.borrow().is_empty(), "the second ask waits");
    let retry = source
        .started()
        .into_iter()
        .rev()
        .find_map(|(id, request)| matches!(request, SourceRequest::Pivot(_)).then_some(id))
        .unwrap();
    let newer = ask(&view, cx, by_city(Expansion::None));
    let older = older.borrow();
    assert_eq!(older.len(), 1);
    assert_eq!(older[0].as_ref().unwrap_err(), "a newer pivot was asked");
    for _ in 0..20 {
        answer(&view, &source, cx);
    }
    let newer = newer.borrow();
    assert_eq!(newer.len(), 1);
    assert_eq!(newer[0].as_ref().unwrap().table.len(), 6);
    assert_eq!(older.len(), 1, "the older one's done ran, with its error");
    assert!(source.cancelled().contains(&retry), "the second ask is let go");
    let (all, none) = (Expansion::All, Expansion::None);
    assert_eq!(asked(&source), [all.clone(), none.clone(), all, none]);
}
