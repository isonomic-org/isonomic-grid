// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The levels of a grouped paged view: the byte budget, groups that
//! vanish from the source, many open groups, and a group of groups
//! that opens in one step.

mod paged_common;

use grid_core::*;
use grid_query::*;
use paged_common::{LATENCY, Source, settle, show};

fn col(id: &str) -> ColumnId {
    ColumnId::new(id)
}

/// Rows grouped three deep: `a` of `outer`, `b` of `middle`, `c` of
/// `inner` keys, and a number.
fn nested(outer: usize, middle: usize, inner: usize, rows: usize) -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("a", "A", ColumnType::Text),
        ColumnSpec::new("b", "B", ColumnType::Text),
        ColumnSpec::new("c", "C", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    let mut n = 0;
    for a in 0..outer {
        for b in 0..middle {
            for c in 0..inner {
                for _ in 0..rows {
                    let keys = [format!("a{a}"), format!("b{b}"), format!("c{c}")];
                    let keys = keys.map(|key| Value::text(&key));
                    let [a, b, c] = keys;
                    table.push(&[a, b, c, Value::Int(n)]).unwrap();
                    n += 1;
                }
            }
        }
    }
    table
}

fn window(table: Table, config: PagedConfig) -> (Source, PagedRows) {
    let source = DelayedSource::new(MemorySource::new(table), LATENCY);
    let paged = PagedRows::new(Box::new(source.clone()), config);
    (source, paged)
}

fn grouped(by: &[&str], expanded: Expansion) -> ViewQuery {
    let group_by = by.iter().map(|id| col(id)).collect();
    ViewQuery { group_by, expanded, ..ViewQuery::default() }
}

/// Shows every line until nothing more arrives.
fn load_all(source: &Source, paged: &mut PagedRows) {
    for _ in 0..100 {
        show(source, paged, 0..paged.row_count().max(1));
        let lines = paged.row_count();
        let loaded = (0..lines).all(|at| paged.group(at).is_some() || paged.row(at).is_some());
        if loaded && !paged.is_loading() {
            return;
        }
    }
    panic!("the view never loaded");
}

#[test]
fn data_rows_past_the_byte_budget_go() {
    let config = PagedConfig {
        block_rows: 10,
        overscan_rows: 10,
        max_bytes: 4_000,
        ..PagedConfig::default()
    };
    let (source, mut paged) = window(nested(1, 1, 1, 500), config);
    paged.set_query(grouped(&["a"], Expansion::All)).unwrap();
    for top in (0..500).step_by(10) {
        show(&source, &mut paged, top..top + 10);
    }
    // The rows shown and their margin stay; the rest went to keep
    // within the bytes allowed.
    assert!(paged.cached_rows() <= 60, "{} rows held", paged.cached_rows());
    assert!(paged.row(1).is_none());
    assert!(paged.row(495).is_some());
}

#[test]
fn the_levels_of_a_group_that_vanished_go() {
    // Blocks of two rows and no margin, so a group off screen is not
    // fetched again.
    let config = PagedConfig { block_rows: 2, overscan_rows: 0, ..PagedConfig::default() };
    let (source, mut paged) = window(nested(3, 1, 1, 4), config);
    paged.set_query(grouped(&["a"], Expansion::All)).unwrap();
    load_all(&source, &mut paged);
    assert_eq!(paged.row_count(), 15);
    assert_eq!(paged.cached_rows(), 15);
    // Every row of the middle group goes at the source while only the
    // first lines are shown.
    source.with(|memory| {
        let ids: Vec<RowId> = (4..8).map(|at| memory.table().row_id(at).unwrap()).collect();
        let edits: Vec<Edit> = ids.into_iter().map(|row| Edit::DeleteRow { row }).collect();
        memory.apply(&edits).unwrap();
    });
    paged.show(0..2, source.now());
    // The window hears of the change, and fetches what it shows again.
    paged.poll(source.now());
    settle(&source, &mut paged);
    assert_eq!(paged.row_count(), 10);
    // The group's row and its four rows are no longer held.
    assert_eq!(paged.cached_rows(), 10);
    assert!(paged.group(5).is_some_and(|group| group.path == [Value::text("a2")]));
}

#[test]
fn many_open_groups_lay_out_and_find_their_rows() {
    let config = PagedConfig {
        block_rows: 500,
        overscan_rows: 0,
        max_fetches: 50,
        ..PagedConfig::default()
    };
    let (source, mut paged) = window(nested(1, 1, 2_000, 1), config);
    paged.set_query(grouped(&["c"], Expansion::All)).unwrap();
    load_all(&source, &mut paged);
    assert_eq!(paged.row_count(), 4_000);
    let positions = paged.loaded_positions();
    assert_eq!(positions.len(), 2_000);
    for line in positions {
        let row = paged.row_id(line).unwrap();
        assert_eq!(paged.position_of(row), Some(line));
        assert!(paged.group(line - 1).is_some());
    }
}

/// The row counts a view goes through while a group opens, the last
/// being where it settles.
fn counts_while_opening(source: &Source, paged: &mut PagedRows, query: ViewQuery) -> Vec<usize> {
    paged.set_query(query).unwrap();
    let mut counts = vec![paged.row_count()];
    paged.show(0..200, source.now());
    for _ in 0..100 {
        if source.waiting() == 0 {
            break;
        }
        source.advance(LATENCY);
        paged.poll(source.now());
        paged.show(0..200, source.now());
        counts.push(paged.row_count());
    }
    counts.dedup();
    counts
}

#[test]
fn a_group_of_groups_opens_in_one_step() {
    let config = paged_common::config(50);
    let (source, mut paged) = window(nested(2, 3, 2, 2), config);
    let closed = Expansion::AllExcept(vec![vec![Value::text("a0")]]);
    paged.set_query(grouped(&["a", "b", "c"], closed)).unwrap();
    load_all(&source, &mut paged);
    // a0 closed; a1 open with 3 groups of 2 groups of 2 rows.
    assert_eq!(paged.row_count(), 2 + 3 + 6 + 12);
    let counts =
        counts_while_opening(&source, &mut paged, grouped(&["a", "b", "c"], Expansion::All));
    // Before, then at once with every level under a0 laid out: its 3
    // groups, each with 2 groups of 2 rows.
    assert_eq!(counts, [23, 23 + 3 * (1 + 2 * 3)], "the rows shifted more than once");
    settle(&source, &mut paged);
}

#[test]
fn a_group_of_groups_shows_though_a_level_under_it_fails() {
    let config = paged_common::config(50);
    let (source, mut paged) = window(nested(2, 2, 1, 1), config);
    paged.set_query(grouped(&["a", "b", "c"], Expansion::None)).unwrap();
    load_all(&source, &mut paged);
    assert_eq!(paged.row_count(), 2);
    paged.set_query(grouped(&["a", "b", "c"], Expansion::All)).unwrap();
    paged.show(0..50, source.now());
    // The groups under a0 and a1 answer; the levels under those fail.
    source.advance(LATENCY);
    paged.poll(source.now());
    paged.show(0..50, source.now());
    source.fail_fetches(Some("down"));
    for _ in 0..3 {
        source.advance(LATENCY);
        paged.poll(source.now());
        paged.show(0..50, source.now());
    }
    // a0 and a1, each with its two groups, whose rows are still to come.
    assert_eq!(paged.row_count(), 6);
    source.fail_fetches(None);
}

#[test]
fn a_group_that_moved_to_a_block_not_fetched_again_comes_back_with_its_rows() {
    let config = PagedConfig { block_rows: 2, overscan_rows: 0, ..PagedConfig::default() };
    let (source, mut paged) = window(nested(3, 1, 1, 1), config);
    paged.set_query(grouped(&["a"], Expansion::All)).unwrap();
    load_all(&source, &mut paged);
    assert_eq!(paged.cached_rows(), 6);
    // A new group comes before a1, which moves to the second block of
    // groups; only the first lines are shown.
    source.with(|memory| {
        let values = vec![Value::text("a05"), Value::text("b0"), Value::text("c0"), Value::Int(9)];
        memory.apply(&[Edit::InsertRow { values, before: None }]).unwrap();
    });
    paged.show(0..2, source.now());
    paged.poll(source.now());
    settle(&source, &mut paged);
    // Three group rows held and the rows of a0 and a2: a1's group row is
    // in a block not fetched again yet, so its level, out of reach, lets
    // its row go; a05's row, off screen, is still to come.
    assert_eq!(paged.cached_rows(), 3 + 2);
    load_all(&source, &mut paged);
    assert_eq!(paged.row_count(), 8);
}

#[test]
fn a_group_of_groups_that_fills_the_view_opens_in_one_step() {
    let config = paged_common::config(50);
    let (source, mut paged) = window(nested(1, 20, 2, 1), config);
    paged.set_query(grouped(&["a", "b", "c"], Expansion::None)).unwrap();
    load_all(&source, &mut paged);
    assert_eq!(paged.row_count(), 1);
    let counts =
        counts_while_opening(&source, &mut paged, grouped(&["a", "b", "c"], Expansion::All));
    // a0, its 20 groups, each with 2 groups of 1 row.
    assert_eq!(counts, [1, 1 + 20 * (1 + 2 * 2)], "the rows shifted more than once");
}

#[test]
fn the_rows_of_a_group_gone_from_a_level_larger_than_the_window_go() {
    let config = PagedConfig { block_rows: 2, overscan_rows: 0, ..PagedConfig::default() };
    let (source, mut paged) = window(nested(6, 1, 1, 2), config);
    paged.set_query(grouped(&["a"], Expansion::All)).unwrap();
    load_all(&source, &mut paged);
    assert_eq!(paged.cached_rows(), 6 + 12);
    // Both rows of a1 go at the source while only the first lines are
    // shown: the level of groups is not all fetched again.
    source.with(|memory| {
        let ids: Vec<RowId> = (2..4).map(|at| memory.table().row_id(at).unwrap()).collect();
        let edits: Vec<Edit> = ids.into_iter().map(|row| Edit::DeleteRow { row }).collect();
        memory.apply(&edits).unwrap();
    });
    paged.show(0..2, source.now());
    paged.poll(source.now());
    settle(&source, &mut paged);
    // a1's two rows are let go, and so are those of a5, whose group row
    // the shorter level of groups no longer holds; before, both stayed
    // held until the groups were closed.
    assert!(paged.cached_rows() <= 6 + 12 - 5, "{} rows held", paged.cached_rows());
    load_all(&source, &mut paged);
    assert_eq!(paged.row_count(), 5 + 10);
}
