// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every data row of one group of a grouped paged view, open or
//! closed, gathered from the source: what a group's box stands for.

mod paged_common;

use grid_core::*;
use grid_query::*;
use paged_common::{LATENCY, config, settle};

/// Rows in three teams by `n % 3`, and a kind by `n % 2` under them.
fn teams(rows: usize) -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("team", "Team", ColumnType::Text),
        ColumnSpec::new("kind", "Kind", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    for n in 0..rows {
        let team = ["core", "apps", "docs"][n % 3];
        let kind = ["odd", "even"][(n + 1) % 2];
        table.push(&[Value::text(team), Value::text(kind), Value::Int(n as i64)]).unwrap();
    }
    table
}

fn grouped(by: &[&str], rows: usize, block: usize) -> (paged_common::Source, PagedRows, Table) {
    let table = teams(rows);
    let source = DelayedSource::new(MemorySource::new(table.clone()), LATENCY);
    let mut paged = PagedRows::new(Box::new(source.clone()), config(block));
    let query = ViewQuery {
        group_by: by.iter().map(|id| ColumnId::new(id)).collect(),
        sort: vec![SortKey { column: ColumnId::new("n"), direction: Direction::Descending }],
        expanded: Expansion::None,
        ..ViewQuery::default()
    };
    paged.set_query(query).unwrap();
    paged.show(0..10, source.now());
    settle(&source, &mut paged);
    (source, paged, table)
}

/// The rows a gather answered, by their `n`.
fn gathered(source: &paged_common::Source, paged: &mut PagedRows, id: RequestId) -> Vec<i64> {
    for _ in 0..1_000 {
        source.advance(LATENCY);
        let polled = paged.poll(source.now());
        for (at, answer) in polled.answers {
            if at == id {
                let Answer::Rows(rows) = answer else { panic!("rows for a gather") };
                let rows = rows.expect("the group's rows");
                let n = |row: &PagedRow| match row.values[2] {
                    Value::Int(n) => n,
                    _ => panic!("an int"),
                };
                return rows.iter().map(n).collect();
            }
        }
    }
    panic!("the gather was never answered")
}

fn group_at(paged: &PagedRows, key: &str) -> PagedGroup {
    (0..paged.row_count())
        .filter_map(|line| paged.group(line))
        .find(|group| group.path.last() == Some(&Value::text(key)))
        .unwrap_or_else(|| panic!("a group {key}"))
}

#[test]
fn a_closed_groups_rows_are_gathered_in_the_views_order() {
    let (source, mut paged, _) = grouped(&["team"], 3_000, 100);
    let core = group_at(&paged, "core");
    assert!(!core.open && core.count == 1_000);
    let id = paged.gather_group(&core).unwrap();
    let rows = gathered(&source, &mut paged, id);
    let want: Vec<i64> = (0..3_000).rev().filter(|n| n % 3 == 0).collect();
    assert_eq!(rows, want, "every row of the group, sorted as the view sorts");
    // The view's own rows are untouched: the group stays closed.
    assert!(!group_at(&paged, "core").open);
}

#[test]
fn a_group_of_groups_gives_the_data_rows_under_them_all() {
    let (source, mut paged, _) = grouped(&["team", "kind"], 60, 7);
    let apps = group_at(&paged, "apps");
    assert_eq!(apps.count, 20);
    let id = paged.gather_group(&apps).unwrap();
    let mut rows = gathered(&source, &mut paged, id);
    rows.sort_unstable();
    let want: Vec<i64> = (0..60).filter(|n| n % 3 == 1).collect();
    assert_eq!(rows, want);
}

#[test]
fn a_group_past_the_gather_limit_or_a_flat_view_is_refused() {
    let table = teams(30);
    let source = DelayedSource::new(MemorySource::new(table), LATENCY);
    let limited = PagedConfig { max_gather_rows: 5, ..config(10) };
    let mut paged = PagedRows::new(Box::new(source.clone()), limited);
    paged.show(0..10, source.now());
    settle(&source, &mut paged);
    let group = PagedGroup::new(0, vec![Value::text("core")], 10);
    assert!(matches!(paged.gather_group(&group), Err(SourceError::Refused(_))), "not grouped");
    let query = ViewQuery { group_by: vec![ColumnId::new("team")], ..ViewQuery::default() };
    paged.set_query(query).unwrap();
    paged.show(0..10, source.now());
    settle(&source, &mut paged);
    let core = group_at(&paged, "core");
    assert!(matches!(paged.gather_group(&core), Err(SourceError::Limit(_))));
    let deep = PagedGroup::new(1, vec![Value::text("core"), Value::text("odd")], 1);
    assert!(matches!(paged.gather_group(&deep), Err(SourceError::Refused(_))));
}
