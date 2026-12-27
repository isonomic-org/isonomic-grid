// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Record batches as a grid table: types, nulls, dictionaries, zones,
//! and what is refused.

use std::sync::Arc;

use arrow_array::types::Int32Type;
use arrow_array::{
    ArrayRef, BinaryArray, BooleanArray, Date64Array, Decimal128Array, DictionaryArray,
    Float32Array, Int64Array, ListArray, NullArray, RecordBatch, StringArray,
    TimestampMillisecondArray, TimestampNanosecondArray, UInt64Array,
};
use grid_arrow::{
    ColumnarError, column_type, table_from_batch, table_from_batches, table_from_columns,
};
use grid_core::{ColumnType, Decimal, Limits, Value};

fn batch(columns: Vec<(&str, ArrayRef)>) -> RecordBatch {
    RecordBatch::try_from_iter(columns).unwrap_or_else(|error| unreachable!("{error}"))
}

#[test]
fn types_and_nulls_map_one_to_one() {
    let decimals = Decimal128Array::from(vec![Some(12_345), None])
        .with_precision_and_scale(10, 2)
        .unwrap_or_else(|error| unreachable!("{error}"));
    let batch = batch(vec![
        ("yes", Arc::new(BooleanArray::from(vec![Some(true), None])) as ArrayRef),
        ("n", Arc::new(Int64Array::from(vec![Some(-4), Some(9)]))),
        ("f", Arc::new(Float32Array::from(vec![Some(0.5), None]))),
        ("price", Arc::new(decimals)),
        ("name", Arc::new(StringArray::from(vec![Some("Ada"), None]))),
        ("blob", Arc::new(BinaryArray::from(vec![Some(&b"\x01\x02"[..]), None]))),
        ("day", Arc::new(Date64Array::from(vec![Some(86_400_000 * 3), None]))),
        ("empty", Arc::new(NullArray::new(2))),
    ]);
    let table = table_from_batch(&batch).unwrap_or_else(|error| unreachable!("{error}"));
    let types: Vec<ColumnType> = table.specs().iter().map(|spec| spec.ty).collect();
    assert_eq!(
        types,
        [
            ColumnType::Bool,
            ColumnType::Int,
            ColumnType::Float,
            ColumnType::Decimal,
            ColumnType::Text,
            ColumnType::Bytes,
            ColumnType::Date,
            ColumnType::Text,
        ]
    );
    assert_eq!(table.specs()[4].id.as_str(), "name");
    assert_eq!(
        table.row(0),
        vec![
            Value::Bool(true),
            Value::Int(-4),
            Value::Float(0.5),
            Value::Decimal(Decimal { mantissa: 12_345, scale: 2 }),
            Value::text("Ada"),
            Value::Bytes(Arc::from(&b"\x01\x02"[..])),
            Value::Date(3),
            Value::Null,
        ]
    );
    // Every cell the validity bitmap marks empty is null.
    let row = table.row(1);
    assert_eq!(row.iter().filter(|value| value.is_null()).count(), 7);
}

#[test]
fn timestamps_are_utc_microseconds_with_a_zone_or_not() {
    let zoned = TimestampMillisecondArray::from(vec![1_500]).with_timezone("+05:00");
    let naive = TimestampNanosecondArray::from(vec![-1]);
    let batch = batch(vec![("at", Arc::new(zoned) as ArrayRef), ("ns", Arc::new(naive))]);
    let table = table_from_batch(&batch).unwrap_or_else(|error| unreachable!("{error}"));
    assert_eq!(table.row(0), vec![Value::DateTime(1_500_000), Value::DateTime(-1)]);
}

#[test]
fn a_dictionary_of_text_is_text() {
    let keys: DictionaryArray<Int32Type> =
        vec![Some("b"), Some("a"), None, Some("b")].into_iter().collect();
    let table = table_from_batch(&batch(vec![("k", Arc::new(keys) as ArrayRef)]))
        .unwrap_or_else(|error| unreachable!("{error}"));
    assert_eq!(table.specs()[0].ty, ColumnType::Text);
    let cells: Vec<Value> = (0..4).map(|row| table.get(row, 0)).collect();
    assert_eq!(cells, [Value::text("b"), Value::text("a"), Value::Null, Value::text("b")]);
}

#[test]
fn a_nested_type_is_refused_naming_the_column() {
    let lists = ListArray::from_iter_primitive::<Int32Type, _, _>(vec![Some(vec![Some(1)])]);
    let error = table_from_batch(&batch(vec![("xs", Arc::new(lists) as ArrayRef)]))
        .err()
        .unwrap_or_else(|| unreachable!());
    assert!(matches!(&error, ColumnarError::Unsupported { column, .. } if column == "xs"));
    assert!(error.to_string().contains("\"xs\""));
    assert_eq!(column_type(&arrow_schema::DataType::Utf8), Some(ColumnType::Text));
}

#[test]
fn columns_of_other_lengths_are_refused() {
    let columns = vec![
        ("a".to_owned(), Arc::new(Int64Array::from(vec![1, 2])) as ArrayRef),
        ("b".to_owned(), Arc::new(Int64Array::from(vec![1])) as ArrayRef),
    ];
    let error = table_from_columns(&columns, Limits::default()).err();
    assert_eq!(error, Some(ColumnarError::Lengths { column: "b".into(), expected: 2, found: 1 }));
}

#[test]
fn no_rows_is_the_columns_alone() {
    let empty = batch(vec![("a", Arc::new(Int64Array::from(Vec::<i64>::new())) as ArrayRef)]);
    let table = table_from_batch(&empty).unwrap_or_else(|error| unreachable!("{error}"));
    assert_eq!((table.len(), table.specs().len()), (0, 1));
}

#[test]
fn more_rows_than_the_limit_are_refused_before_mapping() {
    let one = batch(vec![("a", Arc::new(Int64Array::from(vec![1, 2, 3])) as ArrayRef)]);
    let limits = Limits { rows: 5, ..Limits::default() };
    let error = table_from_batches(&[one.clone(), one.clone()], limits).err();
    assert_eq!(error, Some(ColumnarError::Rows { rows: 6, limit: 5 }));
    let limits = Limits { rows: 6, ..Limits::default() };
    let table = table_from_batches(&[one.clone(), one], limits)
        .unwrap_or_else(|error| unreachable!("{error}"));
    assert_eq!(table.len(), 6);
}

#[test]
fn values_the_store_cannot_hold_name_their_row() {
    let big = UInt64Array::from(vec![1, u64::MAX]);
    let error = table_from_batch(&batch(vec![("u", Arc::new(big) as ArrayRef)])).err();
    assert!(
        matches!(error, Some(ColumnarError::Value { ref column, row: 1, .. }) if column == "u")
    );
    let other = batch(vec![("x", Arc::new(StringArray::from(vec!["a"])) as ArrayRef)]);
    let first = batch(vec![("y", Arc::new(StringArray::from(vec!["a"])) as ArrayRef)]);
    let error = table_from_batches(&[first, other], Limits::default()).err();
    assert_eq!(error, Some(ColumnarError::Schema { batch: 1 }));
}
