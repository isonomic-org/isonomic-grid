// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The edit log against the in-memory source: its limit, what cuts
//! redo, failures, and long mixed histories.

use grid_core::*;
use grid_interact::EditLog;
use grid_query::MemorySource;

fn source(rows: i64) -> MemorySource {
    let specs = vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ];
    let mut table = Table::new(specs);
    for n in 0..rows {
        table.push(&[Value::text(&format!("row {n}")), Value::Int(n)]).unwrap();
    }
    MemorySource::new(table)
}

/// Every row with its ID, in ID order.
fn by_id(source: &MemorySource) -> Vec<(RowId, Vec<Value>)> {
    let table = source.table();
    let mut rows: Vec<_> =
        (0..table.len()).map(|row| (table.row_id(row).unwrap(), table.row(row))).collect();
    rows.sort_by_key(|(id, _)| *id);
    rows
}

fn set(row: RowId, n: i64) -> Edit {
    Edit::SetCell { row, column: ColumnId::new("n"), value: Value::Int(n) }
}

fn n_of(source: &MemorySource, row: RowId) -> Value {
    source.table().get(source.table().row_of(row).unwrap(), 1)
}

#[test]
fn the_log_keeps_only_its_limit_of_steps() {
    let mut source = source(1);
    let row = source.table().row_id(0).unwrap();
    let mut log = EditLog::new(3);
    for n in 1..=5 {
        log.apply(&mut source, &[set(row, n)]).unwrap();
    }
    for expected in [4, 3, 2] {
        assert!(log.undo(&mut source).unwrap().is_some());
        assert_eq!(n_of(&source, row), Value::Int(expected));
    }
    assert!(!log.can_undo(), "the two oldest steps are gone");
    assert_eq!(log.undo(&mut source).unwrap(), None);
    assert_eq!(n_of(&source, row), Value::Int(2));
    // Redo brings back all three, and never more than the limit.
    for expected in [3, 4, 5] {
        assert!(log.redo(&mut source).unwrap().is_some());
        assert_eq!(n_of(&source, row), Value::Int(expected));
    }
    assert_eq!(log.redo(&mut source).unwrap(), None);
    for _ in 0..3 {
        assert!(log.undo(&mut source).unwrap().is_some());
    }
    assert!(!log.can_undo());

    // A limit of zero still keeps the last step.
    let mut log = EditLog::new(0);
    log.apply(&mut source, &[set(row, 7)]).unwrap();
    log.apply(&mut source, &[set(row, 8)]).unwrap();
    assert!(log.undo(&mut source).unwrap().is_some());
    assert_eq!(n_of(&source, row), Value::Int(7));
    assert!(!log.can_undo() && log.can_redo());
}

#[test]
fn only_an_edit_that_changes_something_cuts_redo() {
    let mut source = source(2);
    let row = source.table().row_id(0).unwrap();
    let mut log = EditLog::new(10);
    assert_eq!(log.undo(&mut source).unwrap(), None);
    assert_eq!(log.redo(&mut source).unwrap(), None);
    log.apply(&mut source, &[set(row, 1)]).unwrap();
    log.apply(&mut source, &[set(row, 2)]).unwrap();
    log.undo(&mut source).unwrap();
    assert!(log.can_redo());

    // A refused batch and an empty one change nothing, so redo stays.
    assert!(log.apply(&mut source, &[set(row, 5), set(RowId(999), 0)]).is_err());
    assert_eq!(log.apply(&mut source, &[]), Ok(vec![]));
    assert!(log.can_redo());
    assert!(log.redo(&mut source).unwrap().is_some());
    assert_eq!(n_of(&source, row), Value::Int(2));

    log.undo(&mut source).unwrap();
    log.undo(&mut source).unwrap();
    assert!(log.can_redo() && !log.can_undo());
    log.apply(&mut source, &[set(row, 9)]).unwrap();
    assert!(!log.can_redo(), "a new edit cuts redo");
    assert_eq!(log.redo(&mut source).unwrap(), None);
    assert_eq!(n_of(&source, row), Value::Int(9));
    assert!(log.undo(&mut source).unwrap().is_some());
    assert_eq!(n_of(&source, row), Value::Int(0));
    assert_eq!(log.undo(&mut source).unwrap(), None);
}

#[test]
fn a_step_undoes_its_edits_newest_first() {
    let mut source = source(2);
    let ids = source.table().row_ids().to_vec();
    let start = by_id(&source);
    let mut log = EditLog::new(10);
    // The same cell twice, a row edited then deleted, a row inserted
    // then deleted: each only undoes right in reverse.
    let changes = log
        .apply(
            &mut source,
            &[
                set(ids[0], 10),
                set(ids[0], 20),
                set(ids[1], 30),
                Edit::DeleteRow { row: ids[1] },
                Edit::insert(vec![Value::text("new")]),
            ],
        )
        .unwrap();
    let Change::Inserted { row: new } = changes[4] else { panic!() };
    log.apply(&mut source, &[set(new, 40), Edit::DeleteRow { row: new }]).unwrap();
    let end = by_id(&source);

    log.undo(&mut source).unwrap();
    assert_eq!(n_of(&source, new), Value::Null);
    let undone = log.undo(&mut source).unwrap().unwrap();
    assert_eq!(undone.len(), 5);
    assert_eq!(by_id(&source), start);
    // Redo puts the inserted row back under the ID the next step names.
    log.redo(&mut source).unwrap();
    assert_eq!(n_of(&source, new), Value::Null);
    assert_eq!(n_of(&source, ids[0]), Value::Int(20));
    log.redo(&mut source).unwrap();
    assert_eq!(by_id(&source), end);
    assert_eq!(log.redo(&mut source).unwrap(), None);
    log.undo(&mut source).unwrap();
    log.undo(&mut source).unwrap();
    assert_eq!(by_id(&source), start);
}

#[test]
fn a_failed_undo_or_redo_changes_nothing_and_can_be_tried_again() {
    let mut source = source(2);
    let ids = source.table().row_ids().to_vec();
    let mut log = EditLog::new(10);
    log.apply(&mut source, &[set(ids[0], 10), set(ids[1], 11)]).unwrap();
    // Someone else deletes a row the step touched.
    let removed = source.apply(&[Edit::DeleteRow { row: ids[1] }]).unwrap();
    let before = by_id(&source);
    assert_eq!(log.undo(&mut source), Err(SourceError::UnknownRow(ids[1])));
    assert_eq!(by_id(&source), before);
    assert!(log.can_undo() && !log.can_redo());
    let Change::Deleted { row, values, .. } = removed[0].clone() else { panic!() };
    source.apply(&[Edit::RestoreRow { row, values, before: None }]).unwrap();
    assert!(log.undo(&mut source).unwrap().is_some());
    assert_eq!((n_of(&source, ids[0]), n_of(&source, ids[1])), (Value::Int(0), Value::Int(1)));

    // The same for redo, which takes the step's edits oldest first.
    source.apply(&[Edit::DeleteRow { row: ids[1] }]).unwrap();
    let before = by_id(&source);
    assert_eq!(log.redo(&mut source), Err(SourceError::UnknownRow(ids[1])));
    assert_eq!(by_id(&source), before, "the half of the step that could apply was taken back");
    assert!(log.can_redo() && !log.can_undo());
    source
        .apply(&[Edit::RestoreRow {
            row: ids[1],
            values: vec![Value::text("row 1")],
            before: None,
        }])
        .unwrap();
    assert!(log.redo(&mut source).unwrap().is_some());
    assert_eq!((n_of(&source, ids[0]), n_of(&source, ids[1])), (Value::Int(10), Value::Int(11)));

    // Undoing a delete fails while its ID is taken, and stays undoable.
    log.apply(&mut source, &[Edit::DeleteRow { row: ids[1] }]).unwrap();
    source.apply(&[Edit::RestoreRow { row: ids[1], values: vec![], before: None }]).unwrap();
    assert_eq!(log.undo(&mut source), Err(SourceError::Conflict));
    assert!(log.can_undo());
    assert_eq!(n_of(&source, ids[1]), Value::Null);
}

/// A small fixed-seed generator: the same history on every run.
struct Seq(u64);

impl Seq {
    fn next(&mut self, below: usize) -> usize {
        self.0 =
            self.0.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        ((self.0 >> 33) as usize) % below
    }
}

fn random_edit(seq: &mut Seq, live: &[RowId], turn: i64) -> Edit {
    let pick = live.get(seq.next(live.len().max(1))).copied();
    match (seq.next(6), pick) {
        (0 | 1, Some(row)) => set(row, turn),
        (2, Some(row)) => Edit::SetCell {
            row,
            column: ColumnId::new("name"),
            value: if turn % 3 == 0 { Value::Null } else { Value::text(&format!("t{}", turn % 7)) },
        },
        (3, Some(row)) => Edit::DeleteRow { row },
        // Now and then an edit the source refuses.
        (4, _) if seq.next(3) == 0 => set(RowId(u64::MAX / 2), 0),
        _ => Edit::insert(vec![Value::text("in"), Value::Int(turn)]),
    }
}

#[test]
fn a_long_mixed_history_undoes_and_redoes_to_the_same_states() {
    let mut source = source(6);
    let mut log = EditLog::new(1_000);
    let mut seq = Seq(7);
    // states[i] is the table after i steps.
    let mut states = vec![by_id(&source)];
    let mut at = 0;
    let mut highest = RowId(0);
    let (mut refused, mut applied) = (0, 0);
    for turn in 0..600 {
        match seq.next(10) {
            0..=4 => {
                let live = source.table().row_ids().to_vec();
                let edits: Vec<Edit> =
                    (0..1 + seq.next(4)).map(|_| random_edit(&mut seq, &live, turn)).collect();
                let before = by_id(&source);
                match log.apply(&mut source, &edits) {
                    Ok(changes) => {
                        for change in &changes {
                            if let Change::Inserted { row } = change {
                                assert!(*row > highest, "a row ID was handed out twice");
                                highest = *row;
                            }
                        }
                        states.truncate(at + 1);
                        states.push(by_id(&source));
                        at += 1;
                        applied += 1;
                    }
                    // A row deleted twice in one batch is refused too.
                    Err(_) => {
                        assert_eq!(by_id(&source), before, "turn {turn}");
                        refused += 1;
                    }
                }
            }
            5..=7 => {
                let undone = log.undo(&mut source).unwrap();
                assert_eq!(undone.is_some(), at > 0, "turn {turn}");
                at = at.saturating_sub(1);
            }
            _ => {
                let redone = log.redo(&mut source).unwrap();
                assert_eq!(redone.is_some(), at + 1 < states.len(), "turn {turn}");
                at = (at + 1).min(states.len() - 1);
            }
        }
        assert_eq!(by_id(&source), states[at], "turn {turn}");
        assert_eq!(log.can_undo(), at > 0);
        assert_eq!(log.can_redo(), at + 1 < states.len());
    }
    assert!(refused > 20 && applied > 100, "{refused} refused, {applied} applied");
    while log.undo(&mut source).unwrap().is_some() {}
    assert_eq!(by_id(&source), states[0]);
    while log.redo(&mut source).unwrap().is_some() {}
    assert_eq!(&by_id(&source), states.last().unwrap());
}

/// The rows in the table's own order, by ID.
fn order(source: &MemorySource) -> Vec<RowId> {
    source.table().row_ids().to_vec()
}

#[test]
fn undo_and_redo_keep_rows_in_their_places() {
    let mut source = source(5);
    let ids = order(&source);
    let mut log = EditLog::new(10);
    log.apply(&mut source, &[Edit::DeleteRow { row: ids[1] }, Edit::DeleteRow { row: ids[3] }])
        .unwrap();
    log.apply(&mut source, &[Edit::MoveRow { row: ids[4], before: Some(ids[0]) }]).unwrap();
    let inserted = log
        .apply(
            &mut source,
            &[
                Edit::InsertRow { values: vec![Value::text("new")], before: Some(ids[2]) },
                set(ids[2], 20),
            ],
        )
        .unwrap();
    let Change::Inserted { row: new } = inserted[0] else { panic!() };
    assert_eq!(order(&source), [ids[4], ids[0], new, ids[2]]);
    for _ in 0..3 {
        log.undo(&mut source).unwrap();
    }
    assert_eq!(order(&source), ids, "every row is back where it was");
    for _ in 0..3 {
        log.redo(&mut source).unwrap();
    }
    assert_eq!(order(&source), [ids[4], ids[0], new, ids[2]]);
    assert_eq!(n_of(&source, ids[2]), Value::Int(20));
}

#[test]
fn a_refused_mixed_batch_leaves_the_order_as_it_was() {
    let mut source = source(4);
    let ids = order(&source);
    let before = by_id(&source);
    let mut log = EditLog::new(10);
    let batch = [
        set(ids[0], 9),
        Edit::MoveRow { row: ids[3], before: Some(ids[0]) },
        Edit::DeleteRow { row: ids[1] },
        Edit::insert(vec![Value::text("end")]),
        Edit::InsertRow { values: vec![Value::text("mid")], before: Some(ids[2]) },
        set(ids[2], 7),
        set(RowId(999), 0),
    ];
    assert_eq!(log.apply(&mut source, &batch), Err(SourceError::UnknownRow(RowId(999))));
    assert_eq!(order(&source), ids);
    assert_eq!(by_id(&source), before);
    assert!(!log.can_undo());
}
