// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A memory source that says a reset in place of more changes than a
//! consumer should go through.

use grid_core::{Change, ColumnId, ColumnSpec, ColumnType, DataSource, Edit, Table, Value};
use grid_query::MemorySource;

fn source(rows: usize) -> MemorySource {
    let mut table = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
    for index in 0..rows {
        table.push(&[Value::Int(index as i64)]).unwrap();
    }
    MemorySource::new(table)
}

fn sets(source: &MemorySource, value: i64, rows: usize) -> Vec<Edit> {
    (0..rows)
        .map(|row| Edit::SetCell {
            row: source.table().row_id(row).unwrap(),
            column: ColumnId::new("n"),
            value: Value::Int(value),
        })
        .collect()
}

#[test]
fn changes_are_listed_until_the_limit_then_reset() {
    let mut source = source(20);
    // With no limit, every change is listed, as before.
    let edits = sets(&source, 100, 20);
    source.apply(&edits).unwrap();
    assert_eq!(source.changes().len(), 20);

    source.set_reset_after(Some(10));
    let edits = sets(&source, 2, 10);
    source.apply(&edits).unwrap();
    assert_eq!(source.changes().len(), 10, "at the limit, still listed");

    // Past it, one reset stands for them all; apply still lists them,
    // so undo is built from every old value.
    let edits = sets(&source, 3, 11);
    let applied = source.apply(&edits).unwrap();
    assert_eq!(applied.len(), 11);
    assert!(matches!(&applied[0], Change::Cell { old: Value::Int(2), .. }));
    // A later batch while the reset waits adds nothing to it.
    let edits = sets(&source, 4, 1);
    source.apply(&edits).unwrap();
    assert_eq!(source.changes(), [Change::Reset]);
    assert!(source.changes().is_empty(), "each once");

    // Batches that add up past the limit reset too.
    for value in 5..8 {
        let edits = sets(&source, value, 4);
        source.apply(&edits).unwrap();
    }
    assert_eq!(source.changes(), [Change::Reset]);

    // A limit set lower than what waits resets at once; none lists all.
    let edits = sets(&source, 9, 5);
    source.apply(&edits).unwrap();
    source.set_reset_after(Some(2));
    assert_eq!(source.changes(), [Change::Reset]);
    source.set_reset_after(None);
    let edits = sets(&source, 10, 20);
    source.apply(&edits).unwrap();
    assert_eq!(source.changes().len(), 20);
}
