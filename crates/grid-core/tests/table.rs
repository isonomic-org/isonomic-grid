// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use grid_core::{
    Column, ColumnId, ColumnSpec, ColumnType, Decimal, Limits, RowId, SourceError, Table, Value,
};

fn people() -> Table {
    Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("age", "Age", ColumnType::Int),
        ColumnSpec::new("score", "Score", ColumnType::Float),
    ])
}

fn row(name: &str, age: i64) -> Vec<Value> {
    vec![Value::text(name), Value::Int(age), Value::Float(age as f64 / 2.0)]
}

/// Every position maps to its ID and back, and every column is as
/// long as the table.
fn assert_consistent(table: &Table) {
    for (at, id) in table.row_ids().iter().enumerate() {
        assert_eq!(table.row_of(*id), Some(at));
        assert_eq!(table.row_id(at), Some(*id));
    }
    assert_eq!(table.row_id(table.len()), None);
    for index in 0..table.specs().len() {
        assert_eq!(table.column(index).unwrap().1.len(), table.len());
    }
}

#[test]
fn ids_are_never_reused_after_removal() {
    let mut table = people();
    let a = table.push(&row("a", 1)).unwrap();
    let b = table.push(&row("b", 2)).unwrap();
    let c = table.push(&row("c", 3)).unwrap();
    table.remove(c).unwrap();
    table.remove(a).unwrap();
    let d = table.push(&row("d", 4)).unwrap();
    assert!(d > c, "an ID issued after a removal is new");
    table.remove(b).unwrap();
    table.remove(d).unwrap();
    assert!(table.is_empty());
    let e = table.push(&row("e", 5)).unwrap();
    assert!(e > d, "an emptied table still does not reuse IDs");
    assert_consistent(&table);
}

#[test]
fn removal_keeps_positions_and_ids_in_step() {
    let mut table = people();
    let ids: Vec<RowId> = (0..6).map(|n| table.push(&row(&format!("r{n}"), n)).unwrap()).collect();
    assert_eq!(table.remove(ids[2]).unwrap(), row("r2", 2));
    assert_eq!(table.remove(ids[0]).unwrap(), row("r0", 0));
    assert_eq!(table.remove(ids[5]).unwrap(), row("r5", 5));
    assert_eq!(table.row_ids(), [ids[1], ids[3], ids[4]]);
    assert_consistent(&table);
    assert_eq!(table.row(1), row("r3", 3));
    assert_eq!(table.row_of(ids[2]), None);
    assert_eq!(table.remove(ids[2]), Err(SourceError::UnknownRow(ids[2])));
    assert_eq!(table.set(ids[2], 0, &Value::Null), Err(SourceError::UnknownRow(ids[2])));
}

#[test]
fn restore_puts_the_row_back_at_the_end_under_its_id() {
    let mut table = people();
    let a = table.push(&row("a", 1)).unwrap();
    let b = table.push(&row("b", 2)).unwrap();
    let values = table.remove(a).unwrap();
    table.restore(a, &values).unwrap();
    assert_eq!(table.row_ids(), [b, a]);
    assert_eq!(table.row(1), values);
    assert_consistent(&table);
    let c = table.push(&row("c", 3)).unwrap();
    assert!(c > b && c != a);
    assert_eq!(table.len(), 3);
    assert_consistent(&table);
}

#[test]
fn restore_of_a_live_id_conflicts_and_changes_nothing() {
    let mut table = people();
    let a = table.push(&row("a", 1)).unwrap();
    let version = table.version();
    assert_eq!(table.restore(a, &row("z", 9)), Err(SourceError::Conflict));
    assert_eq!(table.len(), 1);
    assert_eq!(table.row(0), row("a", 1));
    assert_eq!(table.version(), version);
}

#[test]
fn restore_of_an_id_never_issued_moves_new_ids_past_it() {
    let mut table = people();
    let a = table.push(&row("a", 1)).unwrap();
    table.restore(RowId(40), &row("far", 40)).unwrap();
    let next = table.push(&row("b", 2)).unwrap();
    assert!(next > RowId(40));
    table.restore(RowId(0), &row("zero", 0)).unwrap();
    let after = table.push(&row("c", 3)).unwrap();
    assert!(after > next);
    assert_eq!(table.row_ids(), [a, RowId(40), next, RowId(0), after]);
    assert_consistent(&table);
}

#[test]
fn a_failed_restore_leaves_the_table_and_its_ids_alone() {
    let mut table = people();
    let a = table.push(&row("a", 1)).unwrap();
    let before = table.clone();
    let wrong = [Value::Int(1)];
    assert_eq!(table.restore(RowId(7), &wrong), Err(SourceError::WrongType(ColumnId::new("name"))));
    let many = vec![Value::Null; 4];
    assert_eq!(table.restore(RowId(7), &many), Err(SourceError::UnknownColumn));
    assert_eq!(table.row_ids(), before.row_ids());
    assert_eq!(table.version(), before.version());
    assert_eq!(table.row_of(RowId(7)), None);
    // The failed restore did not reserve the ID it named.
    assert_eq!(table.push(&row("b", 2)).unwrap(), RowId(a.0 + 1));
    assert_consistent(&table);
}

#[test]
fn restore_respects_the_row_limit() {
    let limits = Limits { rows: 1, ..Limits::default() };
    let mut table = Table::with_limits(people().specs().to_vec(), limits);
    let a = table.push(&row("a", 1)).unwrap();
    assert_eq!(table.restore(RowId(9), &row("b", 2)), Err(SourceError::Limit("rows")));
    assert_eq!(table.push(&row("b", 2)), Err(SourceError::Limit("rows")));
    let values = table.remove(a).unwrap();
    table.restore(a, &values).unwrap();
    assert_eq!(table.row_ids(), [a]);
}

#[test]
fn a_zero_row_limit_refuses_every_row() {
    let limits = Limits { rows: 0, ..Limits::default() };
    let mut table = Table::with_limits(people().specs().to_vec(), limits);
    assert_eq!(table.push(&[]), Err(SourceError::Limit("rows")));
    assert!(table.is_empty());
    assert_eq!(table.version(), 0);
}

#[test]
fn the_column_limit_truncates_the_schema() {
    let limits = Limits { columns: 2, ..Limits::default() };
    let mut table = Table::with_limits(people().specs().to_vec(), limits);
    assert_eq!(table.specs().len(), 2);
    assert_eq!(table.column_index(&ColumnId::new("score")), None);
    assert!(table.column(2).is_none());
    assert_eq!(table.push(&row("a", 1)), Err(SourceError::UnknownColumn));
    let id = table.push(&[Value::text("a"), Value::Int(1)]).unwrap();
    assert_eq!(table.set(id, 2, &Value::Float(1.0)), Err(SourceError::UnknownColumn));
    assert_eq!(table.get(0, 2), Value::Null);

    let none = Limits { columns: 0, ..Limits::default() };
    let mut empty = Table::with_limits(people().specs().to_vec(), none);
    assert!(empty.specs().is_empty());
    assert_eq!(empty.push(&[Value::Null]), Err(SourceError::UnknownColumn));
    let id = empty.push(&[]).unwrap();
    assert_eq!(empty.row(0), Vec::<Value>::new());
    assert_eq!(empty.remove(id).unwrap(), Vec::<Value>::new());
    empty.restore(id, &[]).unwrap();
    assert_eq!(empty.row_ids(), [id]);
}

#[test]
fn the_checked_constructors_refuse_columns_past_the_limit() {
    let specs = people().specs().to_vec();
    let two = Limits { columns: 2, ..Limits::default() };
    let err = Table::try_with_limits(specs.clone(), two).unwrap_err();
    assert_eq!(err, SourceError::Limit("columns"));
    let exact = Limits { columns: specs.len(), ..Limits::default() };
    assert_eq!(Table::try_with_limits(specs.clone(), exact).unwrap().specs().len(), specs.len());
    assert_eq!(Table::try_new(specs.clone()).unwrap().specs().len(), specs.len());
    let none = Limits { columns: 0, ..Limits::default() };
    assert!(Table::try_with_limits(Vec::new(), none).unwrap().specs().is_empty());
}

#[test]
fn the_cell_size_limit_is_inclusive_and_counts_bytes() {
    let limits = Limits { cell_bytes: 4, ..Limits::default() };
    let specs = vec![
        ColumnSpec::new("t", "T", ColumnType::Text),
        ColumnSpec::new("j", "J", ColumnType::Json),
        ColumnSpec::new("b", "B", ColumnType::Bytes),
        ColumnSpec::new("c", "C", ColumnType::Custom),
    ];
    let mut table = Table::with_limits(specs, limits);
    let id = table.push(&[Value::text("abcd")]).unwrap();
    let limit = Err(SourceError::Limit("cell size"));
    assert_eq!(table.set(id, 0, &Value::text("abcde")), limit);
    // Two characters, six bytes.
    assert_eq!(table.set(id, 0, &Value::text("日本")), limit);
    assert_eq!(table.set(id, 1, &Value::Json(Arc::from("[1,2]"))), limit);
    assert_eq!(table.set(id, 2, &Value::Bytes(Arc::from([0u8; 5]))), limit);
    assert_eq!(table.set(id, 3, &Value::Custom(Arc::from("12345"))), limit);
    let long = [Value::Null, Value::Null, Value::Bytes(Arc::from([0u8; 5]))];
    assert_eq!(table.push(&long), Err(SourceError::Limit("cell size")));
    assert_eq!(table.len(), 1);
    assert_eq!(table.row(0), [Value::text("abcd"), Value::Null, Value::Null, Value::Null]);
    table.set(id, 2, &Value::Bytes(Arc::from([7u8; 4]))).unwrap();
    assert_eq!(table.get(0, 2), Value::Bytes(Arc::from([7u8; 4])));
}

#[test]
fn a_rejected_push_stores_nothing_in_any_column() {
    let mut table = people();
    table.push(&row("a", 1)).unwrap();
    let version = table.version();
    // The first two values are fine; the third is not.
    let bad = [Value::text("b"), Value::Int(2), Value::text("x")];
    assert_eq!(table.push(&bad), Err(SourceError::WrongType(ColumnId::new("score"))));
    assert_eq!(table.len(), 1);
    assert_eq!(table.version(), version);
    assert_consistent(&table);
    let Some((_, Column::Text(text))) = table.column(0) else { panic!("a text column") };
    assert_eq!(text.code_of("b"), None, "a refused row leaves no string behind");
    assert_eq!(table.push(&row("c", 3)).unwrap(), RowId(2));
}

#[test]
fn every_type_refuses_every_other_types_value() {
    let samples = [
        (ColumnType::Bool, Value::Bool(true)),
        (ColumnType::Int, Value::Int(-3)),
        (ColumnType::Float, Value::Float(1.5)),
        (ColumnType::Decimal, Value::Decimal(Decimal { mantissa: i128::MIN, scale: 255 })),
        (ColumnType::Text, Value::text("")),
        (ColumnType::Date, Value::Date(i32::MIN)),
        (ColumnType::DateTime, Value::DateTime(i64::MIN)),
        (ColumnType::Duration, Value::Duration(i64::MAX)),
        (ColumnType::Choice, Value::Choice(u32::MAX)),
        (ColumnType::Choices, Value::Choices(vec![u32::MAX, 0])),
        (ColumnType::Ref, Value::Ref(u64::MAX)),
        (ColumnType::Json, Value::Json(Arc::from("{}"))),
        (ColumnType::Bytes, Value::Bytes(Arc::from([0u8, 255]))),
        (ColumnType::Custom, Value::Custom(Arc::from("x"))),
    ];
    for (ty, own) in &samples {
        let mut table = Table::new(vec![ColumnSpec::new("c", "C", *ty)]);
        let id = table.push(&[]).unwrap();
        assert_eq!(table.get(0, 0), Value::Null);
        for (other, value) in &samples {
            let widened = *ty == ColumnType::Float && *other == ColumnType::Int;
            if other == ty || widened {
                continue;
            }
            assert_eq!(
                table.set(id, 0, value),
                Err(SourceError::WrongType(ColumnId::new("c"))),
                "{ty:?} took {value:?}"
            );
            assert_eq!(table.get(0, 0), Value::Null);
        }
        // The type's own extreme value comes back exactly, as does null.
        assert_eq!(table.set(id, 0, own).unwrap(), Value::Null);
        assert_eq!(table.get(0, 0), *own, "{ty:?} round trip");
        assert_eq!(table.set(id, 0, &Value::Null).unwrap(), *own);
        assert_eq!(table.get(0, 0), Value::Null);
        let values = table.remove(id).unwrap();
        table.restore(id, &values).unwrap();
        assert_eq!(table.row(0), [Value::Null]);
    }
}

#[test]
fn a_float_column_widens_integers_and_keeps_special_floats() {
    let mut table = Table::new(vec![ColumnSpec::new("f", "F", ColumnType::Float)]);
    let id = table.push(&[Value::Int(3)]).unwrap();
    assert_eq!(table.get(0, 0), Value::Float(3.0));
    assert_eq!(table.set(id, 0, &Value::Float(f64::NAN)).unwrap(), Value::Float(3.0));
    assert!(matches!(table.get(0, 0), Value::Float(v) if v.is_nan()), "not-a-number is not null");
    table.set(id, 0, &Value::Float(f64::NEG_INFINITY)).unwrap();
    assert_eq!(table.get(0, 0), Value::Float(f64::NEG_INFINITY));
    table.set(id, 0, &Value::Float(-0.0)).unwrap();
    assert!(matches!(table.get(0, 0), Value::Float(v) if v == 0.0 && v.is_sign_negative()));
}

#[test]
fn short_rows_fill_with_nulls_and_reads_out_of_range_are_null() {
    let mut table = people();
    let id = table.push(&[Value::text("only")]).unwrap();
    assert_eq!(table.row(0), [Value::text("only"), Value::Null, Value::Null]);
    assert_eq!(table.get(1, 0), Value::Null);
    assert_eq!(table.get(usize::MAX, usize::MAX), Value::Null);
    assert_eq!(table.row(5), vec![Value::Null; 3]);
    assert_eq!(table.row_id(usize::MAX), None);
    assert_eq!(table.row_of(RowId(u64::MAX)), None);
    assert_eq!(table.set(id, usize::MAX, &Value::Null), Err(SourceError::UnknownColumn));
    assert_eq!(table.remove(RowId(0)), Err(SourceError::UnknownRow(RowId(0))));
}

#[test]
fn the_version_grows_with_each_change_and_only_then() {
    let mut table = people();
    let mut last = table.version();
    let mut grew = |table: &Table, what: &str| {
        assert!(table.version() > last, "{what} grows the version");
        last = table.version();
    };
    let a = table.push(&row("a", 1)).unwrap();
    grew(&table, "push");
    table.set(a, 1, &Value::Int(2)).unwrap();
    grew(&table, "set");
    let values = table.remove(a).unwrap();
    grew(&table, "remove");
    table.restore(a, &values).unwrap();
    grew(&table, "restore");
    let version = table.version();
    let _ = table.set(a, 1, &Value::text("no"));
    let _ = table.set(a, 9, &Value::Null);
    let _ = table.remove(RowId(99));
    let _ = table.restore(a, &values);
    let _ = table.push(&[Value::Int(1)]);
    assert_eq!(table.version(), version, "a refused change leaves the version alone");
}

#[test]
fn a_clone_is_independent_of_its_original() {
    let mut table = people();
    let a = table.push(&row("a", 1)).unwrap();
    let mut copy = table.clone();
    let in_copy = copy.push(&row("b", 2)).unwrap();
    copy.set(a, 0, &Value::text("changed")).unwrap();
    assert_eq!(table.len(), 1);
    assert_eq!(table.get(0, 0), Value::text("a"));
    assert_eq!(table.push(&row("c", 3)).unwrap(), in_copy, "each copy issues its own IDs");
}

#[test]
fn many_removals_and_restores_keep_every_row_reachable() {
    let mut table = people();
    let ids: Vec<RowId> =
        (0..500).map(|n| table.push(&row(&format!("r{n}"), n)).unwrap()).collect();
    let mut held = Vec::new();
    for id in ids.iter().step_by(3) {
        held.push((*id, table.remove(*id).unwrap()));
    }
    assert_consistent(&table);
    for (id, values) in held.iter().rev() {
        table.restore(*id, values).unwrap();
    }
    assert_eq!(table.len(), 500);
    assert_consistent(&table);
    for (n, id) in ids.iter().enumerate() {
        let at = table.row_of(*id).unwrap();
        assert_eq!(table.row(at), row(&format!("r{n}"), n as i64));
    }
    let fresh = table.push(&row("new", 0)).unwrap();
    assert!(ids.iter().all(|id| *id < fresh));
}
