// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A grouped grid over a paged source: group rows as on a table,
//! groups opened and closed by their keys, and aggregates in the
//! format of their columns.

extern crate ui as gpui;

mod common;
mod paged_support;

use common::{keys, settle, text};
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
    let source = DelayedSource::new(MemorySource::new(table), LATENCY);
    let (view, vcx) = open_on(cx, Box::new(source.clone()));
    pump(&source, &view, vcx);
    (source, view, vcx)
}

fn open_on(
    cx: &mut TestAppContext,
    boxed: Box<dyn PagedSource>,
) -> (Entity<GridView>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let config = PagedConfig { block_rows: 50, overscan_rows: 50, ..PagedConfig::default() };
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| GridState::paged_with(boxed, config, cx));
        let view = GridView::new(state, cx);
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
        view
    });
    settle(vcx);
    (view, vcx)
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
    // Durations total as durations, on a clock as the cells show them.
    let sum = (0..300).filter(|index| index % 3 == 1).sum::<i64>() * 1_500_000;
    let sum = grid_formats::duration_text(sum);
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

/// Names, and a number that is not a number on every third row.
fn odd_numbers(rows: usize) -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("x", "X", ColumnType::Float),
    ]);
    for index in 0..rows {
        let x = if index % 3 == 0 { f64::NAN } else { (index % 2) as f64 };
        table.push(&[Value::text(&format!("row {index:03}")), Value::Float(x)]).unwrap();
    }
    table
}

fn nan_open() -> ViewQuery {
    ViewQuery {
        group_by: vec![ColumnId::new("x")],
        expanded: Expansion::Only(vec![vec![Value::Float(f64::NAN)]]),
        ..ViewQuery::default()
    }
}

#[ui::test]
fn an_open_not_a_number_group_settles_and_keeps_a_find(cx: &mut TestAppContext) {
    let (source, view, cx) = open_paged(cx, odd_numbers(30));
    with(&view, cx, |state, cx| state.set_query(nan_open(), cx));
    // Rows settle: the same query again asks for nothing.
    pump(&source, &view, cx);
    let rows = with(&view, cx, |state, _| state.row_count());
    assert_eq!(rows, 3 + 10);
    let asked = source.started().len();
    with(&view, cx, |state, cx| state.set_query(nan_open(), cx));
    pump(&source, &view, cx);
    assert_eq!(source.started().len(), asked);
    // The source's answer to a find over this query is kept: rows
    // 0, 3, 6 and 9 are in the open group.
    keys(cx, "secondary-shift-f");
    cx.simulate_input("row 00");
    settle(cx);
    pump(&source, &view, cx);
    assert_eq!(view.read_with(cx, |view, _| view.find_label()).as_deref(), Some("4 matches"));
}

/// A source that does not find.
struct NoFind(paged_support::Source);

impl PagedSource for NoFind {
    fn schema(&self) -> &[ColumnSpec] {
        self.0.schema()
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities { find: false, ..self.0.capabilities() }
    }
    fn start(&mut self, id: RequestId, request: SourceRequest) {
        self.0.start(id, request);
    }
    fn poll(&mut self) -> Vec<(RequestId, SourceReply)> {
        self.0.poll()
    }
}

#[ui::test]
fn find_in_a_grouped_view_looks_through_its_loaded_rows(cx: &mut TestAppContext) {
    let source = DelayedSource::new(MemorySource::new(odd_numbers(30)), LATENCY);
    let (view, cx) = open_on(cx, Box::new(NoFind(source.clone())));
    pump(&source, &view, cx);
    with(&view, cx, |state, cx| state.set_query(nan_open(), cx));
    pump(&source, &view, cx);
    keys(cx, "secondary-shift-f");
    cx.simulate_input("row 0");
    settle(cx);
    let label = view.read_with(cx, |view, _| view.find_label());
    assert_eq!(label.as_deref(), Some("10 matches in loaded rows"));
    keys(cx, "enter");
    let at = with(&view, cx, |state, _| state.selection().active);
    assert!(with(&view, cx, |state, _| state.row_id(at.row).is_some()), "{at:?}");
}
