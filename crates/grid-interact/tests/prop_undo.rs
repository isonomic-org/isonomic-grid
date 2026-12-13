// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Property: undo restores. Any sequence of user actions against the
//! in-memory source (cell edits of every type, rows added, deleted and
//! moved, batches refused part way), undone to the start, gives back
//! the table it began with, row IDs and order included; redone to the
//! end, it gives back the table it reached. A refused batch changes
//! nothing, and no row ID is handed out twice.
//!
//! Seeded: `GRID_PROP_SEED`, `GRID_PROP_CASES` and `GRID_PROP_BASE` as
//! `qa/props/harness.rs` says.

#[path = "../../../qa/props/harness.rs"]
mod harness;

use std::collections::HashSet;

use grid_core::*;
use grid_interact::EditLog;
use grid_query::MemorySource;
use harness::{Rng, check};

const TYPES: [ColumnType; 6] = [
    ColumnType::Text,
    ColumnType::Int,
    ColumnType::Float,
    ColumnType::Bool,
    ColumnType::Date,
    ColumnType::Decimal,
];

/// A value of the type, null now and then, odd values often.
fn value(rng: &mut Rng, ty: ColumnType) -> Value {
    if rng.one_in(6) {
        return Value::Null;
    }
    match ty {
        ColumnType::Text => {
            let words = ["", "a", "B", "é", "Été", "x y", "  ", "\t", "row", "ROW", "ß", "日本"];
            Value::text(&format!("{}{}", rng.pick(&words), rng.pick(&words)))
        }
        ColumnType::Int => Value::Int(match rng.below(4) {
            0 => i64::MIN,
            1 => i64::MAX,
            _ => rng.range(-1000, 1000),
        }),
        ColumnType::Float => Value::Float(match rng.below(6) {
            0 => f64::NAN,
            1 => f64::INFINITY,
            2 => -0.0,
            _ => rng.range(-10_000, 10_000) as f64 / 7.0,
        }),
        ColumnType::Bool => Value::Bool(rng.coin()),
        ColumnType::Date => Value::Date(rng.range(-50_000, 50_000) as i32),
        _ => Value::Decimal(Decimal {
            mantissa: i128::from(rng.range(-1_000_000, 1_000_000)),
            scale: rng.below(5) as u8,
        }),
    }
}

/// The table as text: values by `Debug`, so not-a-number matches
/// itself, with each row's ID, in the table's order.
fn snapshot(source: &MemorySource) -> Vec<String> {
    let table = source.table();
    (0..table.len()).map(|row| format!("{:?} {:?}", table.row_id(row), table.row(row))).collect()
}

fn table(rng: &mut Rng) -> (MemorySource, Vec<ColumnType>) {
    let types: Vec<ColumnType> = (0..1 + rng.below(5)).map(|_| *rng.pick(&TYPES)).collect();
    let specs = types
        .iter()
        .enumerate()
        .map(|(at, ty)| ColumnSpec::new(&format!("c{at}"), &format!("C{at}"), *ty))
        .collect();
    let mut table = Table::new(specs);
    for _ in 0..rng.below(30) {
        let row: Vec<Value> = types.iter().map(|ty| value(rng, *ty)).collect();
        table.push(&row).unwrap();
    }
    (MemorySource::new(table), types)
}

/// One user action: one to five edits, now and then ending on an edit
/// that cannot apply, which refuses the whole batch.
fn action(rng: &mut Rng, source: &MemorySource, types: &[ColumnType]) -> Vec<Edit> {
    let ids = source.table().row_ids().to_vec();
    let pick = |rng: &mut Rng| {
        if ids.is_empty() || rng.one_in(10) { None } else { Some(*rng.pick(&ids)) }
    };
    let mut edits = Vec::new();
    for _ in 0..1 + rng.below(5) {
        let edit = match rng.below(10) {
            0..=4 => match pick(rng) {
                Some(row) => {
                    let column = rng.below(types.len());
                    Edit::SetCell {
                        row,
                        column: ColumnId::new(&format!("c{column}")),
                        value: value(rng, types[column]),
                    }
                }
                None => continue,
            },
            5 | 6 => Edit::InsertRow {
                values: types.iter().map(|ty| value(rng, *ty)).collect(),
                before: pick(rng),
            },
            7 => match pick(rng) {
                Some(row) => Edit::DeleteRow { row },
                None => continue,
            },
            _ => match pick(rng) {
                Some(row) => Edit::MoveRow { row, before: pick(rng) },
                None => continue,
            },
        };
        edits.push(edit);
    }
    if rng.one_in(8) {
        edits.push(Edit::SetCell {
            row: RowId(u64::MAX - 3),
            column: ColumnId::new("c0"),
            value: Value::Null,
        });
    }
    edits
}

#[test]
fn undo_restores_and_redo_replays() {
    check("undo_restores", 300, |rng| {
        let (mut source, types) = table(rng);
        let mut log = EditLog::new(usize::MAX);
        let start = snapshot(&source);
        let mut issued: HashSet<RowId> = source.table().row_ids().iter().copied().collect();
        let mut steps = 0;
        for step in 0..1 + rng.below(40) {
            let edits = action(rng, &source, &types);
            let before = snapshot(&source);
            match log.apply(&mut source, &edits) {
                Ok(changes) => {
                    steps += usize::from(!changes.is_empty());
                    for change in &changes {
                        if let Change::Inserted { row } = change {
                            assert!(
                                issued.insert(*row),
                                "step {step}: ID {row:?} handed out again"
                            );
                        }
                    }
                }
                Err(_) => assert_eq!(snapshot(&source), before, "step {step}: refused yet changed"),
            }
        }
        let end = snapshot(&source);
        let mut undone = 0;
        while log.undo(&mut source).expect("undo applies").is_some() {
            undone += 1;
        }
        assert_eq!(undone, steps, "every action undoes");
        assert_eq!(snapshot(&source), start, "undo to the start restores the table");
        while log.redo(&mut source).expect("redo applies").is_some() {}
        assert_eq!(snapshot(&source), end, "redo to the end replays every action");
    });
}
