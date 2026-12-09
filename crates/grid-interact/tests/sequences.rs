// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stress: long seeded sequences of edits, refused batches, undo and
//! redo against the in-memory source, with queries in between. After
//! every step the table must be exactly one of the states the history
//! went through, row order included, and no row ID may come back.

use std::collections::HashSet;

use grid_core::*;
use grid_interact::{EditLog, continue_series};
use grid_query::{MemorySource, ViewRow, execute};

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: usize) -> usize {
        (self.next() % n.max(1) as u64) as usize
    }
}

fn col(name: &str) -> ColumnId {
    ColumnId::new(name)
}

type Snapshot = Vec<(RowId, Vec<Value>)>;

fn snapshot(source: &MemorySource) -> Snapshot {
    let table = source.table();
    (0..table.len()).map(|row| (table.row_id(row).unwrap(), table.row(row))).collect()
}

fn source(rows: usize) -> MemorySource {
    let specs = vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
        ColumnSpec::new("x", "X", ColumnType::Float),
    ];
    let mut table = Table::new(specs);
    for at in 0..rows {
        let row = [
            Value::text(&format!("row {}", at % 37)),
            Value::Int(at as i64 % 101),
            Value::Float(at as f64 / 3.0),
        ];
        table.push(&row).unwrap();
    }
    MemorySource::new(table)
}

/// The table is consistent with itself: IDs unique and indexed.
fn assert_consistent(source: &MemorySource) {
    let table = source.table();
    let ids: HashSet<RowId> = table.row_ids().iter().copied().collect();
    assert_eq!(ids.len(), table.len(), "row IDs are unique");
    for (at, id) in table.row_ids().iter().enumerate() {
        assert_eq!(table.row_of(*id), Some(at), "the index finds row {id:?}");
    }
}

/// One user action: a few edits of one kind or a mix, sometimes with
/// a bad edit at the end that must make the whole batch refused.
fn action(rng: &mut Rng, source: &MemorySource) -> (Vec<Edit>, bool) {
    let table = source.table();
    let ids = table.row_ids();
    let pick = |rng: &mut Rng| {
        if ids.is_empty() { RowId(u64::MAX - 1) } else { ids[rng.below(ids.len())] }
    };
    let mut edits = Vec::new();
    for _ in 0..1 + rng.below(6) {
        edits.push(match rng.below(10) {
            0..=3 => Edit::SetCell {
                row: pick(rng),
                column: col(["name", "n", "x"][rng.below(3)]),
                value: Value::Null,
            },
            4 | 5 => Edit::InsertRow {
                values: vec![Value::text("new"), Value::Int(rng.below(1000) as i64)],
                before: if rng.next() & 1 == 0 { None } else { Some(pick(rng)) },
            },
            6 | 7 => Edit::DeleteRow { row: pick(rng) },
            _ => Edit::MoveRow {
                row: pick(rng),
                before: if rng.next() & 1 == 0 { None } else { Some(pick(rng)) },
            },
        });
    }
    // Give cell edits a value of the column's type.
    for edit in &mut edits {
        if let Edit::SetCell { column, value, .. } = edit {
            *value = match column.as_str() {
                "name" => Value::text(&format!("v{}", rng.below(50))),
                "n" => Value::Int(rng.below(500) as i64),
                _ => Value::Float(rng.below(500) as f64 / 7.0),
            };
        }
    }
    let bad = rng.below(8) == 0;
    if bad {
        edits.push(Edit::SetCell {
            row: RowId(u64::MAX - 2),
            column: col("n"),
            value: Value::Null,
        });
    }
    (edits, bad)
}

fn run_history(seed: u64, steps: usize, rows: usize) {
    let mut rng = Rng(seed);
    let mut source = source(rows);
    let mut log = EditLog::new(64);
    // States the history went through, and where it is among them.
    let mut states: Vec<Snapshot> = vec![snapshot(&source)];
    let mut at = 0;
    let mut issued: HashSet<RowId> = source.table().row_ids().iter().copied().collect();
    for step in 0..steps {
        match rng.below(10) {
            0..=5 => {
                let (edits, bad) = action(&mut rng, &source);
                let before = snapshot(&source);
                match log.apply(&mut source, &edits) {
                    Ok(changes) => {
                        assert!(!bad, "step {step}: a batch with a bad edit was taken");
                        for change in &changes {
                            if let Change::Inserted { row } = change {
                                assert!(issued.insert(*row), "step {step}: ID {row:?} reused");
                            }
                        }
                        if !changes.is_empty() {
                            states.truncate(at + 1);
                            states.push(snapshot(&source));
                            at += 1;
                        }
                    }
                    Err(_) => {
                        assert_eq!(snapshot(&source), before, "step {step}: refused, unchanged")
                    }
                }
            }
            6 | 7 => {
                if log.undo(&mut source).unwrap().is_some() {
                    at -= 1;
                    assert_eq!(snapshot(&source), states[at], "step {step}: undo");
                }
            }
            8 => {
                if log.redo(&mut source).unwrap().is_some() {
                    at += 1;
                    assert_eq!(snapshot(&source), states[at], "step {step}: redo");
                }
            }
            _ => {
                let sort = vec![SortKey {
                    column: col(["name", "n", "x"][rng.below(3)]),
                    direction: Direction::Descending,
                }];
                let query = ViewQuery {
                    sort,
                    filter: Some(Filter::Is {
                        column: col("n"),
                        compare: Compare::Lt,
                        value: Value::Int(250),
                    }),
                    group_by: if rng.next() & 1 == 0 { vec![col("name")] } else { vec![] },
                    ..ViewQuery::default()
                };
                let result = execute(source.table(), &query).unwrap();
                let shown = result.rows.iter().filter(|r| matches!(r, ViewRow::Data { .. }));
                assert_eq!(shown.count(), result.matched);
                let expected = (0..source.table().len())
                    .filter(|row| matches!(source.table().get(*row, 1), Value::Int(n) if n < 250))
                    .count();
                assert_eq!(result.matched, expected, "step {step}: filter count");
            }
        }
        assert_consistent(&source);
    }
    // Undo as far as the log goes; each step lands on an earlier state.
    while log.undo(&mut source).unwrap().is_some() {
        at -= 1;
        assert_eq!(snapshot(&source), states[at]);
    }
}

#[test]
fn long_mixed_histories_undo_and_redo_exactly() {
    for seed in [1, 2, 3, 0x5eed, 0xfeed_beef] {
        run_history(seed, 1_500, 40);
    }
}

#[test]
fn histories_on_a_larger_table_stay_exact() {
    run_history(77, 400, 20_000);
}

#[test]
fn histories_that_empty_the_table_and_fill_it_again() {
    run_history(9, 2_000, 2);
}

#[test]
fn a_hundred_thousand_row_step_undoes_in_place() {
    let mut source = source(100_000);
    let mut log = EditLog::new(8);
    let before = snapshot(&source);
    let ids = source.table().row_ids().to_vec();
    let deletes: Vec<Edit> =
        ids.iter().step_by(2).map(|row| Edit::DeleteRow { row: *row }).collect();
    log.apply(&mut source, &deletes).unwrap();
    assert_eq!(source.table().len(), 50_000);
    log.undo(&mut source).unwrap().unwrap();
    assert_eq!(snapshot(&source), before);
    log.redo(&mut source).unwrap().unwrap();
    assert_eq!(source.table().len(), 50_000);
}

#[test]
fn a_hundred_thousand_cell_step_undoes_in_one_go() {
    let mut source = source(100_000);
    let mut log = EditLog::new(8);
    let before = snapshot(&source);
    let ids = source.table().row_ids().to_vec();
    let seed = [Value::Int(1), Value::Int(4)];
    let values = continue_series(&seed, ids.len());
    let edits: Vec<Edit> = ids
        .iter()
        .zip(values)
        .map(|(row, value)| Edit::SetCell { row: *row, column: col("n"), value })
        .collect();
    log.apply(&mut source, &edits).unwrap();
    let last = source.table().get(ids.len() - 1, 1);
    assert_eq!(last, Value::Int(4 + 3 * 100_000));
    log.undo(&mut source).unwrap().unwrap();
    assert_eq!(snapshot(&source), before);
}

#[test]
fn a_series_that_would_overflow_repeats_its_seed() {
    let seed = [Value::Int(i64::MAX - 2), Value::Int(i64::MAX - 1)];
    assert_eq!(continue_series(&seed, 3), vec![seed[0].clone(), seed[1].clone(), seed[0].clone()]);
    let dates = [Value::Date(i32::MAX - 1), Value::Date(i32::MAX)];
    assert_eq!(continue_series(&dates, 1), vec![dates[0].clone()]);
    let floats = [Value::Float(f64::MAX / 2.0), Value::Float(f64::MAX)];
    let more = continue_series(&floats, 2);
    assert_eq!(more.len(), 2);
    let text = [
        Value::text("x99999999999999999999999999998"),
        Value::text("x99999999999999999999999999999"),
    ];
    assert_eq!(continue_series(&text, 2).len(), 2);
}

#[test]
fn navigation_on_a_huge_view_stays_in_bounds() {
    use grid_interact::{Cell, Move, Selection};
    let (rows, columns) = (usize::MAX, 2_000);
    let mut selection = Selection::at(Cell::default());
    for step in [Move::LastCell, Move::PageDown, Move::Next, Move::Down, Move::Right] {
        let to = selection.navigate(step, rows, columns, usize::MAX, false);
        assert!(to.row < rows && to.column < columns);
    }
    assert_eq!(selection.active, Cell { row: usize::MAX - 1, column: 1_999 });
    selection.navigate(Move::FirstCell, rows, columns, 1, true);
    assert_eq!(selection.ranges.len(), 1);
}

#[test]
fn a_range_over_every_position_counts_without_overflow() {
    use grid_interact::{Cell, CellRange};
    let range = CellRange { anchor: Cell::default(), head: Cell { row: usize::MAX, column: 3 } };
    assert_eq!(range.cell_count(), usize::MAX);
    let column = CellRange { anchor: Cell::default(), head: Cell { row: usize::MAX, column: 0 } };
    assert_eq!(column.cell_count(), usize::MAX);
    let wide = CellRange { anchor: Cell::default(), head: Cell { row: 0, column: usize::MAX } };
    assert_eq!(wide.cell_count(), usize::MAX);
    let one = CellRange { anchor: Cell { row: 7, column: 2 }, head: Cell { row: 7, column: 2 } };
    assert_eq!(one.cell_count(), 1);
}
