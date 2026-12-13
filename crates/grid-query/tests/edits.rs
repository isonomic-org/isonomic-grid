// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Edit batches against the in-memory source: what a refused batch
//! leaves behind, and what restoring rows does to IDs.

use grid_core::*;
use grid_query::*;

fn col(id: &str) -> ColumnId {
    ColumnId::new(id)
}

fn table(limits: Limits) -> Table {
    let specs = vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ];
    let mut table = Table::with_limits(specs, limits);
    for (name, n) in [("a", 1), ("b", 2), ("c", 3)] {
        table.push(&[Value::text(name), Value::Int(n)]).unwrap();
    }
    table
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
    Edit::SetCell { row, column: col("n"), value: Value::Int(n) }
}

fn insert(name: &str) -> Edit {
    Edit::insert(vec![Value::text(name)])
}

#[test]
fn a_refused_batch_takes_back_every_kind_of_edit() {
    let mut source = MemorySource::new(table(Limits::default()));
    let ids: Vec<RowId> = source.table().row_ids().to_vec();
    let before = by_id(&source);
    let sorted = ViewQuery {
        sort: vec![SortKey { column: col("name"), direction: Direction::Descending }],
        ..ViewQuery::default()
    };
    let ids_shown = |source: &mut MemorySource| -> Vec<RowId> {
        let rows = source.view(&sorted).unwrap().rows.clone();
        rows.iter()
            .filter_map(|row| if let ViewRow::Data { id, .. } = row { Some(*id) } else { None })
            .collect()
    };
    let shown = ids_shown(&mut source);

    let endings = [
        (set(RowId(999), 0), SourceError::UnknownRow(RowId(999))),
        (Edit::DeleteRow { row: RowId(999) }, SourceError::UnknownRow(RowId(999))),
        (
            Edit::SetCell { row: ids[2], column: col("nope"), value: Value::Null },
            SourceError::UnknownColumn,
        ),
        (
            Edit::SetCell { row: ids[2], column: col("n"), value: Value::text("x") },
            SourceError::WrongType(col("n")),
        ),
        (Edit::insert(vec![Value::Null; 3]), SourceError::UnknownColumn),
        (Edit::RestoreRow { row: ids[2], values: vec![], before: None }, SourceError::Conflict),
    ];
    for (bad, error) in endings {
        let batch = [
            set(ids[0], 10),
            set(ids[0], 11),
            Edit::DeleteRow { row: ids[1] },
            insert("d"),
            Edit::SetCell { row: ids[2], column: col("name"), value: Value::text("zz") },
            Edit::RestoreRow { row: ids[1], values: vec![Value::text("other")], before: None },
            Edit::DeleteRow { row: ids[0] },
            bad,
        ];
        assert_eq!(source.apply(&batch), Err(error));
        assert_eq!(by_id(&source), before);
        assert!(source.changes().is_empty(), "a refused batch reports nothing");
        assert_eq!(ids_shown(&mut source), shown);
    }
    // A batch refused at its first edit, and an empty one.
    assert!(source.apply(&[set(RowId(999), 0), set(ids[0], 5)]).is_err());
    assert_eq!(source.apply(&[]), Ok(vec![]));
    assert_eq!(by_id(&source), before);
    assert!(source.changes().is_empty());
}

#[test]
fn a_refused_batch_never_hands_its_row_ids_out_again() {
    let mut source = MemorySource::new(table(Limits::default()));
    let Change::Inserted { row: kept } = source.apply(&[insert("d")]).unwrap()[0].clone() else {
        panic!()
    };
    assert!(source.apply(&[insert("e"), insert("f"), set(RowId(999), 0)]).is_err());
    assert_eq!(source.table().len(), 4);
    let Change::Inserted { row: next } = source.apply(&[insert("g")]).unwrap()[0].clone() else {
        panic!()
    };
    assert!(next.0 > kept.0 + 2, "the IDs of the two rolled-back rows stay spent");

    // The same after a delete and a restore: new rows come after
    // every ID that was ever in the table.
    source.apply(&[Edit::DeleteRow { row: next }]).unwrap();
    let Change::Inserted { row: later } = source.apply(&[insert("h")]).unwrap()[0].clone() else {
        panic!()
    };
    assert!(later > next);
    source
        .apply(&[Edit::RestoreRow { row: next, values: vec![Value::text("g")], before: None }])
        .unwrap();
    assert_eq!(source.table().get(source.table().row_of(next).unwrap(), 0), Value::text("g"));
    assert_eq!(source.table().get(source.table().row_of(later).unwrap(), 0), Value::text("h"));
}

#[test]
fn a_batch_refused_at_the_row_limit_puts_its_deleted_rows_back() {
    let limits = Limits { rows: 3, ..Limits::default() };
    let mut source = MemorySource::new(table(limits));
    let ids: Vec<RowId> = source.table().row_ids().to_vec();
    let before = by_id(&source);
    // Two deletes make room for two rows; the third insert is over.
    let batch = [
        Edit::DeleteRow { row: ids[0] },
        Edit::DeleteRow { row: ids[2] },
        insert("x"),
        insert("y"),
        insert("z"),
    ];
    assert_eq!(source.apply(&batch), Err(SourceError::Limit("rows")));
    assert_eq!(by_id(&source), before);
    assert_eq!(source.apply(&batch[..4]).map(|changes| changes.len()), Ok(4));
    assert_eq!(source.table().len(), 3);
}

#[test]
fn restoring_a_row_checks_it_like_an_insert() {
    let limits = Limits { rows: 3, cell_bytes: 4, ..Limits::default() };
    let mut source = MemorySource::new(table(limits));
    let ids: Vec<RowId> = source.table().row_ids().to_vec();
    let before = by_id(&source);
    let restore = |row, values: Vec<Value>| Edit::RestoreRow { row, values, before: None };
    assert_eq!(source.apply(&[restore(RowId(50), vec![])]), Err(SourceError::Limit("rows")));
    source.apply(&[Edit::DeleteRow { row: ids[1] }]).unwrap();
    assert_eq!(
        source.apply(&[restore(ids[1], vec![Value::Int(1)])]),
        Err(SourceError::WrongType(col("name")))
    );
    assert_eq!(
        source.apply(&[restore(ids[1], vec![Value::text("12345")])]),
        Err(SourceError::Limit("cell size"))
    );
    assert_eq!(
        source.apply(&[restore(ids[1], vec![Value::Null; 3])]),
        Err(SourceError::UnknownColumn)
    );
    assert!(source.table().row_of(ids[1]).is_none(), "a refused restore leaves no row behind");
    assert_eq!(source.table().len(), 2);
    // Missing trailing values are null, as for an insert.
    source.apply(&[restore(ids[1], vec![Value::text("b")])]).unwrap();
    assert_eq!(source.table().row(source.table().row_of(ids[1]).unwrap())[1], Value::Null);
    source.apply(&[set(ids[1], 2)]).unwrap();
    assert_eq!(by_id(&source), before);
}

fn rename(id: &str, title: &str) -> Edit {
    Edit::RenameColumn { column: col(id), title: title.to_owned() }
}

#[test]
fn a_rename_changes_the_title_and_undoes_by_its_inverse() {
    let mut source = MemorySource::new(table(Limits::default()));
    assert!(source.capabilities().rename_columns);
    let version = source.table().version();
    let changes = source.apply(&[rename("n", "  Count ")]).unwrap();
    let renamed = Change::Renamed { column: col("n"), old: "N".into(), new: "Count".into() };
    assert_eq!(changes, vec![renamed.clone()]);
    assert_eq!(source.table().specs()[1].title, "Count");
    assert!(source.table().version() > version);
    assert_eq!(renamed.inverse(), Some(rename("n", "N")));
    source.apply(&Change::undo_all(&changes)).unwrap();
    assert_eq!(source.table().specs()[1].title, "N");
    assert!(rename("n", "x").is_schema() && !rename("n", "x").is_structural());
}

#[test]
fn a_bad_rename_is_refused_with_the_whole_batch() {
    let mut source = MemorySource::new(table(Limits::default()));
    let ids: Vec<RowId> = source.table().row_ids().to_vec();
    let before = by_id(&source);
    let long = "x".repeat(limits::MAX_TITLE_CHARS + 1);
    for bad in [rename("n", "   "), rename("n", &long), rename("gone", "Gone")] {
        assert!(source.apply(&[set(ids[0], 9), rename("name", "Who"), bad]).is_err());
        assert_eq!(by_id(&source), before);
        assert_eq!(source.table().specs()[0].title, "Name");
    }
    let most = "y".repeat(limits::MAX_TITLE_CHARS);
    assert!(source.apply(&[rename("n", &most)]).is_ok());
}
