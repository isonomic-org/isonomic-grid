// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A grouped grid over a paged source: group rows as on a table,
//! groups opened and closed by their keys, and aggregates in the
//! format of their columns.

extern crate ui as gpui;

mod common;
mod paged_support;

use common::text;
use grid_core::*;
use grid_gpui::{GridState, GridView};
use grid_query::{DelayedSource, MemorySource, PagedConfig};
use paged_support::{LATENCY, pump, with};
use ui::{AppContext as _, Entity, Focusable as _, TestAppContext, VisualTestContext};

fn timed(rows: usize) -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("team", "Team", ColumnType::Text),
        ColumnSpec::new("took", "Took", ColumnType::Duration),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    for index in 0..rows {
        let team = [Value::text("core"), Value::text("apps"), Value::Null][index % 3].clone();
        let took = Value::Duration(index as i64 * 1_500_000);
        table.push(&[team, took, Value::Int(index as i64)]).unwrap();
    }
    table
}

fn open_paged(
    cx: &mut TestAppContext,
    table: Table,
) -> (paged_support::Source, Entity<GridView>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let source = DelayedSource::new(MemorySource::new(table), LATENCY);
    let boxed: Box<dyn PagedSource> = Box::new(source.clone());
    let config = PagedConfig { block_rows: 50, overscan_rows: 50, ..PagedConfig::default() };
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| GridState::paged_with(boxed, config, cx));
        let view = GridView::new(state, cx);
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
        view
    });
    common::settle(vcx);
    pump(&source, &view, vcx);
    (source, view, vcx)
}

fn query() -> ViewQuery {
    let took = |function| Aggregate { column: ColumnId::new("took"), function };
    ViewQuery {
        group_by: vec![ColumnId::new("team")],
        aggregates: vec![
            took(AggregateFn::Sum),
            took(AggregateFn::Average),
            took(AggregateFn::Count),
        ],
        ..ViewQuery::default()
    }
}

/// What a grid shows of its first rows: each cell's text, and the
/// aggregates of its group rows, then the totals.
fn shown(state: &Entity<GridState>, cx: &mut VisualTestContext, rows: usize) -> Vec<String> {
    state.update(cx, |state, _| {
        let mut lines = Vec::new();
        for row in 0..rows {
            let cells: Vec<String> = (0..3).map(|column| state.cell_text(row, column)).collect();
            let figures: Vec<String> =
                (0..3).filter_map(|index| state.aggregate_text(row, index)).collect();
            lines.push(format!("{} | {}", cells.join(" "), figures.join(" ")));
        }
        let totals: Vec<String> = (0..3).filter_map(|index| state.total_text(index)).collect();
        lines.push(totals.join(" "));
        lines
    })
}

#[ui::test]
fn group_rows_and_aggregates_show_as_on_a_table(cx: &mut TestAppContext) {
    let (source, view, cx) = open_paged(cx, timed(300));
    let local = cx.update(|_, cx| cx.new(|cx| GridState::new(timed(300), cx)));
    local.update(cx, |state, cx| state.set_query(query(), cx));
    let want = shown(&local, cx, 12);
    let rows = local.update(cx, |state, _| state.row_count());

    with(&view, cx, |state, cx| state.set_query(query(), cx));
    pump(&source, &view, cx);
    let paged = view.read_with(cx, |view, _| view.state().clone());
    assert_eq!(with(&view, cx, |state, _| state.row_count()), rows);
    assert_eq!(shown(&paged, cx, 12), want);
    assert!(with(&view, cx, |state, _| state.is_group(0) && state.row_id(0).is_none()));
    // Durations total as durations: seconds, as the cells show them.
    let sum = (0..300).filter(|index| index % 3 == 1).sum::<i64>() as f64 * 1.5;
    assert!(want.iter().any(|line| line.contains(&format!("| {sum}"))), "{want:?}");
}

#[ui::test]
fn a_group_opens_and_closes_by_its_keys(cx: &mut TestAppContext) {
    let (source, view, cx) = open_paged(cx, timed(3_000));
    with(&view, cx, |state, cx| state.group_by(vec![ColumnId::new("team")], cx));
    pump(&source, &view, cx);
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 3 + 3_000);
    let first = text(&view, cx, 0, 0);
    assert!(first.starts_with('▾') && first.ends_with("(1000)"), "{first}");
    assert!(with(&view, cx, |state, _| state.row_id(1).is_some()));

    // Closed: its rows go, the next group follows at once.
    with(&view, cx, |state, cx| state.toggle_group(0, cx));
    pump(&source, &view, cx);
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 3 + 2_000);
    assert!(text(&view, cx, 0, 0).starts_with('▸'));
    assert!(with(&view, cx, |state, _| state.is_group(1)));
    let closed = with(&view, cx, |state, _| state.query().expanded.clone());
    assert!(matches!(&closed, Expansion::AllExcept(paths) if paths.len() == 1));

    // Opened again: its rows are fetched by its path.
    let asked = source.started().len();
    with(&view, cx, |state, cx| state.toggle_group(0, cx));
    pump(&source, &view, cx);
    let by_path = source.started()[asked..].iter().any(|(_, request)| {
        matches!(request, SourceRequest::Fetch(fetch) if fetch.group_path.len() == 1)
    });
    assert!(by_path);
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 3 + 3_000);
    assert!(with(&view, cx, |state, _| state.row_id(1).is_some()));
}
