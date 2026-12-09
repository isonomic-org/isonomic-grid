// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cell edits in a grouped view over a paged source: shown at once,
//! sent, and every level fetched again once taken; row edits and
//! gathers refused with the reason.

mod paged_common;

use grid_core::*;
use grid_query::*;
use paged_common::{LATENCY, Source, settle, show};

fn col(id: &str) -> ColumnId {
    ColumnId::new(id)
}

/// Rows in teams "a" (0 to 4) and "b" (5 to 9), grouped by team with
/// a sum of `n`, every group open.
fn teams() -> (Source, PagedRows) {
    let mut table = Table::new(vec![
        ColumnSpec::new("team", "Team", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    for at in 0..10 {
        let team = if at < 5 { "a" } else { "b" };
        table.push(&[Value::text(team), Value::Int(at)]).unwrap();
    }
    let source = DelayedSource::new(MemorySource::new(table), LATENCY);
    let mut paged = PagedRows::new(Box::new(source.clone()), paged_common::config(10));
    let sum = Aggregate { column: col("n"), function: AggregateFn::Sum };
    let query = ViewQuery {
        group_by: vec![col("team")],
        aggregates: vec![sum],
        expanded: Expansion::All,
        ..ViewQuery::default()
    };
    paged.set_query(query).unwrap();
    show(&source, &mut paged, 0..20);
    (source, paged)
}

fn set(row: RowId, column: &str, value: Value) -> Edit {
    Edit::SetCell { row, column: col(column), value }
}

fn sum_of(paged: &PagedRows, line: usize) -> Value {
    paged.group(line).unwrap().aggregates[0].clone()
}

#[test]
fn a_cell_edit_shows_at_once_and_the_figures_follow_the_source() {
    let (source, mut paged) = teams();
    // Line 0 is group "a"; line 1 its first row, n = 0.
    let row = paged.row_id(1).unwrap();
    assert_eq!(sum_of(&paged, 0), Value::Int(10));
    let (id, shown) = paged.send(&[set(row, "n", Value::Int(100))]).unwrap();
    assert_eq!(shown.len(), 1);
    assert_eq!(paged.value(1, 1), Some(&Value::Int(100)));
    let polls = settle(&source, &mut paged);
    let settled: Vec<&Settled> = polls.iter().flat_map(|polled| &polled.settled).collect();
    assert!(settled.iter().any(|settled| settled.id == id && settled.outcome.is_ok()));
    show(&source, &mut paged, 0..20);
    assert_eq!(paged.value(1, 1), Some(&Value::Int(100)));
    assert_eq!(sum_of(&paged, 0), Value::Int(110));
}

#[test]
fn a_cell_that_moves_its_row_to_another_group_is_found_there() {
    let (source, mut paged) = teams();
    let row = paged.row_id(1).unwrap();
    paged.send(&[set(row, "team", Value::text("b"))]).unwrap();
    settle(&source, &mut paged);
    show(&source, &mut paged, 0..20);
    let a = paged.group(0).unwrap();
    assert_eq!((a.path, a.count), (vec![Value::text("a")], 4));
    let line = paged.position_of(row).unwrap();
    assert!(line > 5, "the row is under b now, at {line}");
    assert_eq!(paged.value(line, 0), Some(&Value::text("b")));
    // Every row of the group that grew is loaded, the last included.
    assert_eq!(paged.row_count(), 2 + 10);
    for line in 0..paged.row_count() {
        assert!(paged.group(line).is_some() || paged.row(line).is_some(), "line {line}");
    }
    assert!(!paged.is_loading());
}

#[test]
fn a_row_that_moves_to_a_group_ahead_is_found_and_loaded() {
    let (source, mut paged) = teams();
    // Row 6 of "b", at line 8, goes to "a".
    let row = paged.row_id(8).unwrap();
    paged.send(&[set(row, "team", Value::text("a"))]).unwrap();
    settle(&source, &mut paged);
    show(&source, &mut paged, 0..20);
    assert!(paged.position_of(row).is_some_and(|line| line < 7));
    for line in 0..paged.row_count() {
        assert!(paged.group(line).is_some() || paged.row(line).is_some(), "line {line}");
    }
}

#[test]
fn a_waiting_edit_stays_on_screen_while_its_block_comes_again() {
    let (source, mut paged) = teams();
    let row = paged.row_id(2).unwrap();
    source.set_latency(LATENCY * 4);
    paged.send(&[set(row, "n", Value::Int(-7))]).unwrap();
    source.set_latency(LATENCY);
    paged.reload();
    paged.show(0..20, source.now());
    // The level's pages come back before the edit is answered.
    source.advance(LATENCY);
    paged.poll(source.now());
    assert_eq!(paged.unsettled(), 1);
    assert_eq!(paged.value(paged.position_of(row).unwrap(), 1), Some(&Value::Int(-7)));
    settle(&source, &mut paged);
    show(&source, &mut paged, 0..20);
    assert_eq!(paged.value(paged.position_of(row).unwrap(), 1), Some(&Value::Int(-7)));
}

#[test]
fn a_refused_cell_is_held_and_put_back() {
    let (source, mut paged) = teams();
    paged.hold_refused(true);
    let row = paged.row_id(3).unwrap();
    source.fail_edits(Some("locked"));
    paged.send(&[set(row, "n", Value::Int(55))]).unwrap();
    settle(&source, &mut paged);
    assert!(paged.is_held(row, &col("n")));
    assert_eq!(paged.value(3, 1), Some(&Value::Int(55)));
    assert!(paged.release(row, &col("n")));
    assert_eq!(paged.value(3, 1), Some(&Value::Int(2)));
}

#[test]
fn row_edits_and_gathers_are_refused_with_the_reason() {
    let (_, mut paged) = teams();
    let row = paged.row_id(1).unwrap();
    let delete = paged.send(&[Edit::DeleteRow { row }]).unwrap_err();
    assert_eq!(
        delete.to_string(),
        "rows cannot be added, deleted or moved while a paged view is grouped"
    );
    let gather = paged.gather(0..5).unwrap_err();
    assert_eq!(
        gather.to_string(),
        "rows not loaded cannot be copied or exported while a paged view is grouped"
    );
    // A cell of a row not loaded is still refused.
    let edit = set(RowId(9_999), "n", Value::Int(1));
    assert!(matches!(paged.send(&[edit]), Err(SourceError::UnknownRow(_))));
}

#[test]
fn a_grouped_view_that_failed_for_a_while_settles_once_its_rows_come() {
    let (source, mut paged) = teams();
    paged.reload();
    source.fail_fetches(Some("down"));
    paged.show(0..20, source.now());
    for _ in 0..3 {
        source.advance(LATENCY);
        paged.poll(source.now());
        paged.show(0..20, source.now());
    }
    source.fail_fetches(None);
    // Past the delay before failed blocks are asked again.
    source.advance(10_000);
    paged.poll(source.now());
    show(&source, &mut paged, 0..20);
    for line in 0..paged.row_count() {
        assert!(paged.group(line).is_some() || paged.row(line).is_some(), "line {line}");
    }
    assert!(!paged.is_loading());
}
