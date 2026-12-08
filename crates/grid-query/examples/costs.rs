// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Timings for three costs logged in `QA_FINDINGS.md` that no test
//! can check without reading the clock: a large checklist filter
//! (QA-004), many open groups (QA-005) and a text order test against
//! an equality test (QA-017). Run with
//! `cargo run --release -p grid-query --example costs`.

use std::time::Instant;

use grid_core::*;
use grid_query::{execute, matching};

fn timed<T>(label: &str, work: impl FnOnce() -> T) -> T {
    let started = Instant::now();
    let out = work();
    println!("{label}: {:?}", started.elapsed());
    out
}

fn text_table(rows: usize, distinct: usize, prefix: &str) -> Table {
    let mut table = Table::new(vec![ColumnSpec::new("s", "S", ColumnType::Text)]);
    for row in 0..rows {
        table.push(&[Value::text(&format!("{prefix}{}", row % distinct))]).expect("push");
    }
    table
}

/// QA-004: 10,000 ticked values over 200,000 rows of 20,000 words.
fn checklist() {
    let table = text_table(200_000, 20_000, "w");
    let wanted = (0..10_000).map(|at| Value::text(&format!("w{at}"))).collect();
    let context = FilterContext { today: 0, utc_offset_minutes: 0, week_start: 0 };
    let filter = ColumnFilter::new("s", Condition::InSet(wanted))
        .to_filter(&table.specs()[0], &context)
        .expect("filter");
    let kept = timed("QA-004 checklist of 10,000 values, 200,000 rows", || {
        matching(&table, &filter).expect("matching").count()
    });
    assert_eq!(kept, 100_000);
}

/// QA-005: 40,000 groups of four rows, every group open.
fn open_groups() {
    let groups = 40_000;
    let mut table = Table::new(vec![
        ColumnSpec::new("g", "G", ColumnType::Int),
        ColumnSpec::new("v", "V", ColumnType::Int),
    ]);
    for row in 0..groups * 4 {
        table.push(&[Value::Int((row % groups) as i64), Value::Int(row as i64)]).expect("push");
    }
    let open = (0..groups).map(|group| vec![Value::Int(group as i64)]).collect();
    let query = ViewQuery {
        group_by: vec![ColumnId::new("g")],
        expanded: Expansion::Only(open),
        ..ViewQuery::default()
    };
    let result = timed("QA-005 40,000 open groups", || execute(&table, &query).expect("execute"));
    assert_eq!(result.rows.len(), groups * 5);
}

/// QA-017: "less than" against "equal to" over 200,000 text rows of
/// 1,000 words.
fn text_order() {
    let table = text_table(200_000, 1_000, "word ");
    for compare in [Compare::Eq, Compare::Lt] {
        let filter =
            Filter::Is { column: ColumnId::new("s"), compare, value: Value::text("word 5") };
        timed(&format!("QA-017 text {compare:?}, 200,000 rows"), || {
            matching(&table, &filter).expect("matching").count()
        });
    }
}

fn main() {
    checklist();
    open_groups();
    text_order();
}
