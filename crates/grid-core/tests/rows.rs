// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Adding, removing and moving rows in batches: order, IDs, inverses
//! and refusals.

use grid_core::*;

fn table(names: &[&str]) -> Table {
    let specs = vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
        ColumnSpec::new("x", "X", ColumnType::Float),
        ColumnSpec::new("ok", "Ok", ColumnType::Bool),
        ColumnSpec::new("j", "J", ColumnType::Json),
    ];
    let mut table = Table::new(specs);
    for (at, name) in names.iter().enumerate() {
        let n = at as i64;
        table
            .push(&[
                Value::text(name),
                Value::Int(n),
                Value::Float(n as f64 / 2.0),
                Value::Bool(at % 2 == 0),
            ])
            .unwrap();
    }
    table
}

fn names(table: &Table) -> Vec<String> {
    (0..table.len()).map(|row| table.get(row, 0).as_str().unwrap_or("-").to_owned()).collect()
}

/// Applies the inverses of a batch's changes, as undo does.
fn undo(table: &mut Table, changes: &[Change]) -> Vec<Change> {
    table.restructure(&Change::undo_all(changes)).unwrap()
}

#[test]
fn rows_are_inserted_moved_and_deleted_in_place() {
    let mut table = table(&["a", "b", "c", "d"]);
    let ids = table.row_ids().to_vec();
    let changes = table
        .restructure(&[Edit::InsertRow {
            values: vec![Value::text("new"), Value::Int(9)],
            before: Some(ids[1]),
        }])
        .unwrap();
    assert_eq!(names(&table), ["a", "new", "b", "c", "d"]);
    let Change::Inserted { row: new } = changes[0] else { panic!("{changes:?}") };
    assert!(new.0 > ids[3].0, "a new row takes a new ID");
    let at = table.row_of(new).unwrap();
    assert_eq!(
        table.row(at),
        vec![Value::text("new"), Value::Int(9), Value::Null, Value::Null, Value::Null]
    );

    table.restructure(&[Edit::MoveRow { row: ids[3], before: Some(ids[0]) }]).unwrap();
    assert_eq!(names(&table), ["d", "a", "new", "b", "c"]);
    table.restructure(&[Edit::MoveRow { row: ids[3], before: None }]).unwrap();
    assert_eq!(names(&table), ["a", "new", "b", "c", "d"]);
    table.restructure(&[Edit::DeleteRow { row: ids[2] }]).unwrap();
    assert_eq!(names(&table), ["a", "new", "b", "d"]);
    // Every typed column follows the order, and the index agrees.
    for (row, id) in table.row_ids().iter().enumerate() {
        assert_eq!(table.row_of(*id), Some(row));
    }
    let b = table.row_of(ids[1]).unwrap();
    assert_eq!(table.row(b)[1..4], [Value::Int(1), Value::Float(0.5), Value::Bool(false)]);
}

#[test]
fn undoing_a_batch_puts_every_row_back_where_it_was() {
    let mut table = table(&["a", "b", "c", "d", "e"]);
    let ids = table.row_ids().to_vec();
    let before: Vec<_> = (0..table.len()).map(|row| table.row(row)).collect();
    let version = table.version();
    let changes = table
        .restructure(&[
            Edit::DeleteRow { row: ids[1] },
            Edit::DeleteRow { row: ids[2] },
            Edit::MoveRow { row: ids[4], before: Some(ids[0]) },
            Edit::InsertRow { values: vec![Value::text("z")], before: Some(ids[3]) },
            Edit::DeleteRow { row: ids[0] },
        ])
        .unwrap();
    assert_eq!(names(&table), ["e", "z", "d"]);
    assert!(table.version() > version);
    let back = undo(&mut table, &changes);
    assert_eq!(names(&table), ["a", "b", "c", "d", "e"]);
    assert_eq!(table.row_ids(), ids.as_slice());
    assert_eq!((0..table.len()).map(|row| table.row(row)).collect::<Vec<_>>(), before);
    // And redo is the inverse of the undo.
    undo(&mut table, &back);
    assert_eq!(names(&table), ["e", "z", "d"]);
}

#[test]
fn a_move_to_where_the_row_already_is_changes_nothing() {
    let mut table = table(&["a", "b", "c"]);
    let ids = table.row_ids().to_vec();
    let version = table.version();
    let moves = [
        Edit::MoveRow { row: ids[0], before: Some(ids[0]) },
        Edit::MoveRow { row: ids[0], before: Some(ids[1]) },
        Edit::MoveRow { row: ids[2], before: None },
    ];
    assert_eq!(table.restructure(&moves), Ok(vec![]));
    assert_eq!(table.version(), version);
    assert_eq!(table.restructure(&[]), Ok(vec![]));
}

#[test]
fn a_place_not_in_the_table_means_the_end() {
    let mut table = table(&["a", "b"]);
    let ids = table.row_ids().to_vec();
    table.restructure(&[Edit::MoveRow { row: ids[0], before: Some(RowId(999)) }]).unwrap();
    assert_eq!(names(&table), ["b", "a"]);
    table
        .restructure(&[Edit::InsertRow {
            values: vec![Value::text("c")],
            before: Some(RowId(999)),
        }])
        .unwrap();
    assert_eq!(names(&table), ["b", "a", "c"]);
}

#[test]
fn a_refused_batch_changes_nothing_but_keeps_its_ids_spent() {
    let mut table = table(&["a", "b", "c"]);
    let ids = table.row_ids().to_vec();
    let before: Vec<_> = (0..table.len()).map(|row| table.row(row)).collect();
    let refusals = [
        (Edit::DeleteRow { row: RowId(999) }, SourceError::UnknownRow(RowId(999))),
        (Edit::MoveRow { row: RowId(999), before: None }, SourceError::UnknownRow(RowId(999))),
        (Edit::RestoreRow { row: ids[2], values: vec![], before: None }, SourceError::Conflict),
        (
            Edit::InsertRow { values: vec![Value::Int(1)], before: Some(ids[0]) },
            SourceError::WrongType(ColumnId::new("name")),
        ),
        (
            Edit::InsertRow { values: vec![Value::Null; 6], before: Some(ids[0]) },
            SourceError::UnknownColumn,
        ),
        (
            Edit::SetCell { row: ids[0], column: ColumnId::new("n"), value: Value::Int(1) },
            SourceError::Unsupported("a cell edit here"),
        ),
    ];
    for (bad, error) in refusals {
        let batch = [
            Edit::InsertRow { values: vec![Value::text("x")], before: Some(ids[1]) },
            Edit::DeleteRow { row: ids[0] },
            Edit::MoveRow { row: ids[2], before: Some(ids[1]) },
            bad,
        ];
        assert_eq!(table.restructure(&batch), Err(error));
        assert_eq!(names(&table), ["a", "b", "c"]);
        assert_eq!(table.row_ids(), ids.as_slice());
        assert_eq!((0..table.len()).map(|row| table.row(row)).collect::<Vec<_>>(), before);
    }
    let changes = table.restructure(&[Edit::InsertRow { values: vec![], before: None }]).unwrap();
    let Change::Inserted { row } = changes[0] else { panic!() };
    assert!(row.0 > ids[2].0 + 6, "the IDs of refused inserts are never handed out: {row:?}");
}

#[test]
fn a_deleted_row_comes_back_under_its_id_and_a_row_limit_holds() {
    let specs = vec![ColumnSpec::new("name", "Name", ColumnType::Text)];
    let mut table = Table::with_limits(specs, Limits { rows: 2, ..Limits::default() });
    let a = table.push(&[Value::text("a")]).unwrap();
    let b = table.push(&[Value::text("b")]).unwrap();
    let full = Edit::InsertRow { values: vec![], before: Some(a) };
    assert_eq!(table.restructure(std::slice::from_ref(&full)), Err(SourceError::Limit("rows")));
    // Delete then restore under the same ID in one batch, then a
    // delete that makes room for an insert.
    let changes = table
        .restructure(&[
            Edit::DeleteRow { row: a },
            Edit::RestoreRow { row: a, values: vec![Value::text("a2")], before: Some(b) },
            Edit::DeleteRow { row: b },
            full,
        ])
        .unwrap();
    assert_eq!(names(&table), ["-", "a2"]);
    assert_eq!(table.row_id(1), Some(a));
    undo(&mut table, &changes);
    assert_eq!(names(&table), ["a", "b"]);
    assert_eq!(table.row_ids(), [a, b]);
}

#[test]
fn text_codes_survive_a_new_order() {
    let mut table = table(&["b", "a", "b", "c"]);
    let ids = table.row_ids().to_vec();
    table
        .restructure(&[
            Edit::MoveRow { row: ids[3], before: Some(ids[0]) },
            Edit::InsertRow { values: vec![Value::text("a")], before: None },
            Edit::InsertRow { values: vec![Value::text("d")], before: Some(ids[1]) },
            Edit::InsertRow { values: vec![Value::Null], before: Some(ids[1]) },
        ])
        .unwrap();
    assert_eq!(names(&table), ["c", "b", "d", "-", "a", "b", "a"]);
    let Some((_, Column::Text(text))) = table.column(0) else { panic!() };
    assert_eq!(text.code_of("a"), Some(text.codes()[4]));
    assert_eq!(text.codes()[4], text.codes()[6]);
    assert!(!text.is_valid(3));
    let ranks = text.ranks();
    let rank = |row: usize| ranks[text.codes()[row] as usize];
    assert!(rank(4) < rank(1) && rank(1) < rank(0) && rank(0) < rank(2));
}
