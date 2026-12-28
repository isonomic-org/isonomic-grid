// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Record batches of the standard columnar interchange format as a grid
//! [`Table`]. Only this crate names the interchange library, and no
//! default build includes it.
//!
//! Each field is a column, its name the column's ID and title. Types map
//! one to one where the store has the type; other types are refused,
//! naming the column:
//!
//! | Batch type | Column type |
//! |---|---|
//! | Boolean | `Bool` |
//! | signed and unsigned integers | `Int` (an unsigned value past `i64::MAX` is refused, naming its row) |
//! | 16-, 32- and 64-bit floats | `Float` |
//! | 128-bit decimals | `Decimal` |
//! | UTF-8 text of every width and view, and dictionaries of it | `Text` |
//! | binary of every width and view | `Bytes` |
//! | 32- and 64-bit dates | `Date` |
//! | timestamps, with a zone or not | `DateTime`, in UTC microseconds |
//! | durations | `Duration`, in microseconds |
//! | null | `Text`, every cell empty |
//!
//! Lists, structs, maps, unions, 256-bit decimals, times of day and
//! intervals are refused rather than turned into text. A timestamp
//! with a zone already counts from the epoch in UTC; one without is
//! read as UTC. Units finer than a microsecond are cut to it.
//!
//! The values are copied once into the store, whose layout is its own.
//! Each cell's validity is read from the batch's validity bitmap.

use std::fmt;
use std::sync::Arc;

use arrow_array::cast::AsArray;
use arrow_array::types::{
    Date32Type, Date64Type, Decimal128Type, DurationMicrosecondType, DurationMillisecondType,
    DurationNanosecondType, DurationSecondType, Float16Type, Float32Type, Float64Type, Int8Type,
    Int16Type, Int32Type, Int64Type, TimestampMicrosecondType, TimestampMillisecondType,
    TimestampNanosecondType, TimestampSecondType, UInt8Type, UInt16Type, UInt32Type, UInt64Type,
};
use arrow_array::{Array, ArrayRef, RecordBatch};
use arrow_schema::{DataType, TimeUnit};
use grid_core::{ColumnSpec, ColumnType, Decimal, Limits, SourceError, Table, Value};

/// Why batches could not become a table.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum ColumnarError {
    /// A column's type has no column type here.
    Unsupported {
        /// The column.
        column: String,
        /// Its type, as the batch names it.
        data_type: String,
    },
    /// A column's length differs from the first column's.
    Lengths {
        /// The column.
        column: String,
        /// The first column's length.
        expected: usize,
        /// This column's.
        found: usize,
    },
    /// A batch's columns differ from the first batch's.
    Schema {
        /// The batch, counted from 0.
        batch: usize,
    },
    /// More rows than the table holds; nothing was mapped.
    Rows {
        /// The rows given.
        rows: usize,
        /// The most the table holds.
        limit: usize,
    },
    /// The columns broke a limit, such as how many there may be.
    Columns(SourceError),
    /// A value the column cannot hold, or that breaks a limit.
    Value {
        /// The column.
        column: String,
        /// The row, counted from 0 across the batches.
        row: usize,
        /// Why.
        error: SourceError,
    },
}

impl fmt::Display for ColumnarError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unsupported { column, data_type } => {
                write!(f, "column \"{column}\": the type {data_type} has no column type")
            }
            Self::Lengths { column, expected, found } => {
                write!(f, "column \"{column}\" has {found} rows, not {expected}")
            }
            Self::Schema { batch } => write!(f, "batch {batch} has other columns than the first"),
            Self::Rows { rows, limit } => write!(f, "{rows} rows; a table holds {limit}"),
            Self::Columns(error) => write!(f, "the columns: {error}"),
            Self::Value { column, row, error } => {
                write!(f, "column \"{column}\", row {row}: {error}")
            }
        }
    }
}

impl std::error::Error for ColumnarError {}

/// The column type a batch type maps to, if any.
pub fn column_type(data_type: &DataType) -> Option<ColumnType> {
    Some(match data_type {
        DataType::Boolean => ColumnType::Bool,
        DataType::Int8
        | DataType::Int16
        | DataType::Int32
        | DataType::Int64
        | DataType::UInt8
        | DataType::UInt16
        | DataType::UInt32
        | DataType::UInt64 => ColumnType::Int,
        DataType::Float16 | DataType::Float32 | DataType::Float64 => ColumnType::Float,
        DataType::Decimal128(_, _) => ColumnType::Decimal,
        DataType::Utf8 | DataType::LargeUtf8 | DataType::Utf8View | DataType::Null => {
            ColumnType::Text
        }
        DataType::Dictionary(_, values)
            if matches!(**values, DataType::Utf8 | DataType::LargeUtf8 | DataType::Utf8View) =>
        {
            ColumnType::Text
        }
        DataType::Binary
        | DataType::LargeBinary
        | DataType::BinaryView
        | DataType::FixedSizeBinary(_) => ColumnType::Bytes,
        DataType::Date32 | DataType::Date64 => ColumnType::Date,
        DataType::Timestamp(_, _) => ColumnType::DateTime,
        DataType::Duration(_) => ColumnType::Duration,
        _ => return None,
    })
}

/// A table of one batch.
pub fn table_from_batch(batch: &RecordBatch) -> Result<Table, ColumnarError> {
    table_from_batches(std::slice::from_ref(batch), Limits::default())
}

/// A table of batches with the same columns, in order, within
/// `limits`. No batches, or batches with no rows, give a table with
/// the first batch's columns and no rows; no batch at all gives none.
pub fn table_from_batches(batches: &[RecordBatch], limits: Limits) -> Result<Table, ColumnarError> {
    let Some(first) = batches.first() else { return Ok(Table::with_limits(Vec::new(), limits)) };
    let schema = first.schema();
    for (at, batch) in batches.iter().enumerate() {
        if batch.schema().fields() != schema.fields() {
            return Err(ColumnarError::Schema { batch: at });
        }
    }
    let rows: usize = batches.iter().map(RecordBatch::num_rows).sum();
    if rows > limits.rows {
        return Err(ColumnarError::Rows { rows, limit: limits.rows });
    }
    let names: Vec<String> = schema.fields().iter().map(|field| field.name().clone()).collect();
    let cell_bytes = limits.cell_bytes;
    let mut table = empty_table(&names, first.columns(), limits)?;
    let mut done = 0;
    for batch in batches {
        push_columns(&mut table, &names, batch.columns(), done, cell_bytes)?;
        done += batch.num_rows();
    }
    Ok(table)
}

/// A table of named columns, which must all have the same length.
pub fn table_from_columns(
    columns: &[(String, ArrayRef)],
    limits: Limits,
) -> Result<Table, ColumnarError> {
    let expected = columns.first().map_or(0, |(_, array)| array.len());
    for (name, array) in columns {
        if array.len() != expected {
            let column = name.clone();
            return Err(ColumnarError::Lengths { column, expected, found: array.len() });
        }
    }
    if expected > limits.rows {
        return Err(ColumnarError::Rows { rows: expected, limit: limits.rows });
    }
    let names: Vec<String> = columns.iter().map(|(name, _)| name.clone()).collect();
    let arrays: Vec<ArrayRef> = columns.iter().map(|(_, array)| array.clone()).collect();
    let cell_bytes = limits.cell_bytes;
    let mut table = empty_table(&names, &arrays, limits)?;
    push_columns(&mut table, &names, &arrays, 0, cell_bytes)?;
    Ok(table)
}

fn empty_table(
    names: &[String],
    arrays: &[ArrayRef],
    limits: Limits,
) -> Result<Table, ColumnarError> {
    let mut specs = Vec::with_capacity(names.len());
    for (name, array) in names.iter().zip(arrays) {
        let ty = column_type(array.data_type()).ok_or_else(|| ColumnarError::Unsupported {
            column: name.clone(),
            data_type: array.data_type().to_string(),
        })?;
        specs.push(ColumnSpec::new(name, name, ty));
    }
    Table::try_with_limits(specs, limits).map_err(ColumnarError::Columns)
}

/// Reads one column's cell at a row.
type Reader<'a> = Box<dyn Fn(usize) -> Result<Value, SourceError> + 'a>;

fn push_columns(
    table: &mut Table,
    names: &[String],
    arrays: &[ArrayRef],
    first_row: usize,
    cell_bytes: usize,
) -> Result<(), ColumnarError> {
    let readers: Vec<Reader<'_>> = arrays.iter().map(|array| reader(array.as_ref())).collect();
    let rows = arrays.first().map_or(0, |array| array.len());
    let mut values = Vec::with_capacity(readers.len());
    for row in 0..rows {
        values.clear();
        for (at, read) in readers.iter().enumerate() {
            let value = read(row).map_err(|error| ColumnarError::Value {
                column: names.get(at).cloned().unwrap_or_default(),
                row: first_row + row,
                error,
            })?;
            values.push(value);
        }
        if let Err(error) = table.push(&values) {
            // A value too large names its column.
            let column = (values.iter().zip(names))
                .find(|(value, _)| size(value) > cell_bytes)
                .map(|(_, name)| name.clone())
                .unwrap_or_default();
            return Err(ColumnarError::Value { column, row: first_row + row, error });
        }
    }
    Ok(())
}

/// A value's size as the table's cell limit counts it.
fn size(value: &Value) -> usize {
    match value {
        Value::Bytes(bytes) => bytes.len(),
        other => other.as_str().map_or(0, str::len),
    }
}

fn micros(value: i64, unit: TimeUnit) -> Result<i64, SourceError> {
    let micros = match unit {
        TimeUnit::Second => value.checked_mul(1_000_000),
        TimeUnit::Millisecond => value.checked_mul(1_000),
        TimeUnit::Microsecond => Some(value),
        TimeUnit::Nanosecond => Some(value.div_euclid(1_000)),
    };
    micros.ok_or(SourceError::Limit("date-time range"))
}

fn reader(array: &dyn Array) -> Reader<'_> {
    macro_rules! read {
        ($array:expr, |$value:ident| $make:expr) => {{
            let array = $array;
            Box::new(move |row: usize| {
                if array.is_null(row) {
                    return Ok(Value::Null);
                }
                let $value = array.value(row);
                $make
            })
        }};
    }
    match array.data_type() {
        DataType::Boolean => read!(array.as_boolean(), |v| Ok(Value::Bool(v))),
        DataType::Int8 => read!(array.as_primitive::<Int8Type>(), |v| Ok(Value::Int(v.into()))),
        DataType::Int16 => read!(array.as_primitive::<Int16Type>(), |v| Ok(Value::Int(v.into()))),
        DataType::Int32 => read!(array.as_primitive::<Int32Type>(), |v| Ok(Value::Int(v.into()))),
        DataType::Int64 => read!(array.as_primitive::<Int64Type>(), |v| Ok(Value::Int(v))),
        DataType::UInt8 => read!(array.as_primitive::<UInt8Type>(), |v| Ok(Value::Int(v.into()))),
        DataType::UInt16 => read!(array.as_primitive::<UInt16Type>(), |v| Ok(Value::Int(v.into()))),
        DataType::UInt32 => read!(array.as_primitive::<UInt32Type>(), |v| Ok(Value::Int(v.into()))),
        DataType::UInt64 => read!(array.as_primitive::<UInt64Type>(), |v| i64::try_from(v)
            .map(Value::Int)
            .map_err(|_| SourceError::Limit("integer range"))),
        DataType::Float16 => {
            read!(array.as_primitive::<Float16Type>(), |v| Ok(Value::Float(v.to_f64())))
        }
        DataType::Float32 => {
            read!(array.as_primitive::<Float32Type>(), |v| Ok(Value::Float(v.into())))
        }
        DataType::Float64 => read!(array.as_primitive::<Float64Type>(), |v| Ok(Value::Float(v))),
        DataType::Decimal128(_, scale) => {
            let scale = *scale;
            read!(array.as_primitive::<Decimal128Type>(), |v| decimal(v, scale))
        }
        DataType::Utf8 => read!(array.as_string::<i32>(), |v| Ok(Value::text(v))),
        DataType::LargeUtf8 => read!(array.as_string::<i64>(), |v| Ok(Value::text(v))),
        DataType::Utf8View => read!(array.as_string_view(), |v| Ok(Value::text(v))),
        DataType::Dictionary(_, _) => dictionary(array),
        DataType::Binary => read!(array.as_binary::<i32>(), |v| Ok(Value::Bytes(Arc::from(v)))),
        DataType::LargeBinary => {
            read!(array.as_binary::<i64>(), |v| Ok(Value::Bytes(Arc::from(v))))
        }
        DataType::BinaryView => read!(array.as_binary_view(), |v| Ok(Value::Bytes(Arc::from(v)))),
        DataType::FixedSizeBinary(_) => {
            read!(array.as_fixed_size_binary(), |v| Ok(Value::Bytes(Arc::from(v))))
        }
        DataType::Date32 => read!(array.as_primitive::<Date32Type>(), |v| Ok(Value::Date(v))),
        DataType::Date64 => read!(array.as_primitive::<Date64Type>(), |v| {
            i32::try_from(v.div_euclid(86_400_000))
                .map(Value::Date)
                .map_err(|_| SourceError::Limit("date range"))
        }),
        DataType::Timestamp(TimeUnit::Second, _) => {
            read!(array.as_primitive::<TimestampSecondType>(), |v| micros(v, TimeUnit::Second)
                .map(Value::DateTime))
        }
        DataType::Timestamp(TimeUnit::Millisecond, _) => read!(
            array.as_primitive::<TimestampMillisecondType>(),
            |v| micros(v, TimeUnit::Millisecond).map(Value::DateTime)
        ),
        DataType::Timestamp(TimeUnit::Microsecond, _) => {
            read!(array.as_primitive::<TimestampMicrosecondType>(), |v| Ok(Value::DateTime(v)))
        }
        DataType::Timestamp(TimeUnit::Nanosecond, _) => read!(
            array.as_primitive::<TimestampNanosecondType>(),
            |v| micros(v, TimeUnit::Nanosecond).map(Value::DateTime)
        ),
        DataType::Duration(TimeUnit::Second) => {
            read!(array.as_primitive::<DurationSecondType>(), |v| micros(v, TimeUnit::Second)
                .map(Value::Duration))
        }
        DataType::Duration(TimeUnit::Millisecond) => read!(
            array.as_primitive::<DurationMillisecondType>(),
            |v| micros(v, TimeUnit::Millisecond).map(Value::Duration)
        ),
        DataType::Duration(TimeUnit::Microsecond) => {
            read!(array.as_primitive::<DurationMicrosecondType>(), |v| Ok(Value::Duration(v)))
        }
        DataType::Duration(TimeUnit::Nanosecond) => read!(
            array.as_primitive::<DurationNanosecondType>(),
            |v| micros(v, TimeUnit::Nanosecond).map(Value::Duration)
        ),
        // Null columns, and types the table refused before reading.
        _ => Box::new(|_| Ok(Value::Null)),
    }
}

/// A decimal's digits and scale; a negative scale is spelled out.
fn decimal(mantissa: i128, scale: i8) -> Result<Value, SourceError> {
    let range = || SourceError::Limit("decimal range");
    if scale >= 0 {
        let scale = u8::try_from(scale).map_err(|_| range())?;
        return Ok(Value::Decimal(Decimal { mantissa, scale }));
    }
    let factor = 10_i128.checked_pow(u32::from(scale.unsigned_abs())).ok_or_else(range)?;
    let mantissa = mantissa.checked_mul(factor).ok_or_else(range)?;
    Ok(Value::Decimal(Decimal { mantissa, scale: 0 }))
}

/// A dictionary of text: each distinct text is made once, and each row
/// takes it by its key.
fn dictionary(array: &dyn Array) -> Reader<'_> {
    let Some(dictionary) = array.as_any_dictionary_opt() else {
        return Box::new(|_| Ok(Value::Null));
    };
    let values = dictionary.values();
    let texts: Vec<Option<Arc<str>>> = match values.data_type() {
        DataType::Utf8 => texts(values.as_string::<i32>().iter()),
        DataType::LargeUtf8 => texts(values.as_string::<i64>().iter()),
        DataType::Utf8View => texts(values.as_string_view().iter()),
        _ => Vec::new(),
    };
    let keys = dictionary.normalized_keys();
    Box::new(move |row| {
        if array.is_null(row) {
            return Ok(Value::Null);
        }
        let text = keys.get(row).and_then(|key| texts.get(*key)).cloned().flatten();
        Ok(text.map_or(Value::Null, Value::Text))
    })
}

fn texts<'a>(values: impl Iterator<Item = Option<&'a str>>) -> Vec<Option<Arc<str>>> {
    values.map(|text| text.map(Arc::from)).collect()
}
