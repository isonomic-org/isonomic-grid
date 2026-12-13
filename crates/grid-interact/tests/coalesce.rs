// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bursts of edits folded into one batch.

use grid_core::*;
use grid_interact::coalesce_edits;
use grid_query::MemorySource;

fn set(row: u64, column: &str, n: i64) -> Edit {
    Edit::SetCell { row: RowId(row), column: ColumnId::new(column), value: Value::Int(n) }
}

#[test]
fn a_cell_set_many_times_keeps_its_last_value() {
    let edits: Vec<Edit> = (0..10_000).map(|n| set(1, "a", n)).collect();
    assert_eq!(coalesce_edits(&edits), vec![set(1, "a", 9_999)]);
}

#[test]
fn other_cells_and_row_edits_stay_in_order() {
    let insert = Edit::InsertRow { values: vec![], before: None };
    let delete = Edit::DeleteRow { row: RowId(3) };
    let edits = vec![
        set(1, "a", 1),
        set(2, "a", 1),
        insert.clone(),
        set(1, "a", 2),
        set(1, "b", 1),
        delete.clone(),
    ];
    assert_eq!(
        coalesce_edits(&edits),
        vec![set(2, "a", 1), insert, set(1, "a", 2), set(1, "b", 1), delete]
    );
    assert!(coalesce_edits(&[]).is_empty());
}

#[test]
fn the_folded_batch_leaves_the_table_as_the_whole_one_does() {
    let specs = vec![
        ColumnSpec::new("a", "A", ColumnType::Int),
        ColumnSpec::new("b", "B", ColumnType::Int),
    ];
    let mut whole = Table::new(specs.clone());
    for n in 0..50 {
        whole.push(&[Value::Int(n), Value::Int(-n)]).unwrap();
    }
    let ids: Vec<RowId> = (0..50).filter_map(|at| whole.row_id(at)).collect();
    // A seeded burst over 50 rows and two columns.
    let mut seed = 0x9E37_79B9_7F4A_7C15u64;
    let edits: Vec<Edit> = (0..5_000)
        .map(|n| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            let column = if seed.is_multiple_of(2) { "a" } else { "b" };
            Edit::SetCell {
                row: ids[(seed >> 8) as usize % ids.len()],
                column: ColumnId::new(column),
                value: Value::Int(n),
            }
        })
        .collect();
    let short = coalesce_edits(&edits);
    assert!(short.len() <= 100);
    let mut folded = MemorySource::new(whole.clone());
    let mut whole = MemorySource::new(whole);
    whole.apply(&edits).unwrap();
    folded.apply(&short).unwrap();
    for at in 0..50 {
        assert_eq!(whole.table().row(at), folded.table().row(at));
    }
}
