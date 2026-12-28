// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A Rust row type as a grid's rows: its schema, its values and back.
//! The `grid-derive` crate derives [`GridRow`] for a struct; the field
//! types it takes are those with a [`CellValue`].

use std::fmt;

use crate::{ColumnId, ColumnSpec, ColumnType, RowId, SourceError, Table, Value};

/// A Rust type a column holds.
#[diagnostic::on_unimplemented(
    message = "`{Self}` is not a type a grid column holds",
    note = "a field may be bool, an integer up to 32 bits unsigned or 64 bits signed, f32, f64, \
            String, or an Option of one; a text from a set of labels needs \
            #[grid(choices(...))], and a list of them #[grid(multi, choices(...))]"
)]
pub trait CellValue: Sized {
    /// The column's type.
    const TYPE: ColumnType;
    /// Whether a cell may be left empty: true for an `Option`, and for
    /// `String`, which reads an empty cell as empty text. Any other
    /// column is required.
    const NULLABLE: bool = false;
    /// The value in a cell.
    fn to_value(&self) -> Value;
    /// The Rust value back from a cell; `None` when the cell does not
    /// hold one, as a null for a field that is not an `Option`.
    fn from_value(value: &Value) -> Option<Self>;
}

macro_rules! ints {
    ($($ty:ty),*) => {$(
        impl CellValue for $ty {
            const TYPE: ColumnType = ColumnType::Int;
            fn to_value(&self) -> Value {
                Value::Int(i64::from(*self))
            }
            fn from_value(value: &Value) -> Option<Self> {
                match value {
                    Value::Int(n) => <$ty>::try_from(*n).ok(),
                    _ => None,
                }
            }
        }
    )*};
}

ints!(i8, i16, i32, i64, u8, u16, u32);

impl CellValue for bool {
    const TYPE: ColumnType = ColumnType::Bool;
    fn to_value(&self) -> Value {
        Value::Bool(*self)
    }
    fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::Bool(yes) => Some(*yes),
            _ => None,
        }
    }
}

impl CellValue for f64 {
    const TYPE: ColumnType = ColumnType::Float;
    fn to_value(&self) -> Value {
        Value::Float(*self)
    }
    fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::Float(n) => Some(*n),
            _ => None,
        }
    }
}

impl CellValue for f32 {
    const TYPE: ColumnType = ColumnType::Float;
    fn to_value(&self) -> Value {
        Value::Float(f64::from(*self))
    }
    fn from_value(value: &Value) -> Option<Self> {
        match value {
            // Narrowed to the nearest f32, as the field was.
            Value::Float(n) => Some(*n as f32),
            _ => None,
        }
    }
}

impl CellValue for String {
    const TYPE: ColumnType = ColumnType::Text;
    const NULLABLE: bool = true;
    fn to_value(&self) -> Value {
        Value::text(self)
    }
    fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::Text(text) => Some(text.to_string()),
            Value::Null => Some(String::new()),
            _ => None,
        }
    }
}

impl<T: CellValue> CellValue for Option<T> {
    const TYPE: ColumnType = T::TYPE;
    const NULLABLE: bool = true;
    fn to_value(&self) -> Value {
        self.as_ref().map_or(Value::Null, T::to_value)
    }
    fn from_value(value: &Value) -> Option<Self> {
        match value {
            Value::Null => Some(None),
            value => T::from_value(value).map(Some),
        }
    }
}

/// A text field that holds one of a column's labels.
#[diagnostic::on_unimplemented(
    message = "`{Self}` cannot hold one of a column's labels",
    note = "a field with #[grid(choices(...))] is a String or an Option<String>"
)]
pub trait ChoiceText: Sized {
    /// Whether the column holds nulls.
    const NULLABLE: bool;
    /// The label, if any.
    fn label(&self) -> Option<&str>;
    /// The field from a label, or from none.
    fn from_label(label: Option<&str>) -> Option<Self>;
}

impl ChoiceText for String {
    const NULLABLE: bool = false;
    fn label(&self) -> Option<&str> {
        Some(self)
    }
    fn from_label(label: Option<&str>) -> Option<Self> {
        label.map(str::to_owned)
    }
}

impl ChoiceText for Option<String> {
    const NULLABLE: bool = true;
    fn label(&self) -> Option<&str> {
        self.as_deref()
    }
    fn from_label(label: Option<&str>) -> Option<Self> {
        Some(label.map(str::to_owned))
    }
}

/// A label as a choice cell: its place among `labels`; a label not
/// among them stays text, which the column refuses.
pub fn choice_value<T: ChoiceText>(labels: &[&str], field: &T) -> Value {
    match field.label() {
        None => Value::Null,
        Some(label) => match labels.iter().position(|known| *known == label) {
            Some(at) => u32::try_from(at).map_or(Value::text(label), Value::Choice),
            None => Value::text(label),
        },
    }
}

/// A choice cell back as its label.
pub fn choice_field<T: ChoiceText>(labels: &[&str], value: &Value) -> Option<T> {
    match value {
        Value::Null => T::from_label(None),
        Value::Choice(at) => T::from_label(Some(labels.get(*at as usize)?)),
        _ => None,
    }
}

/// Labels as a multi-choice cell; one not among `labels` keeps the
/// whole list as text, which the column refuses.
pub fn choices_value(labels: &[&str], field: &[String]) -> Value {
    let mut picked = Vec::with_capacity(field.len());
    for label in field {
        match labels.iter().position(|known| known == label).map(u32::try_from) {
            Some(Ok(at)) => picked.push(at),
            _ => return Value::text(&field.join(", ")),
        }
    }
    Value::Choices(picked)
}

/// A multi-choice cell back as its labels.
pub fn choices_field(labels: &[&str], value: &Value) -> Option<Vec<String>> {
    match value {
        Value::Null => Some(Vec::new()),
        Value::Choices(picked) => picked
            .iter()
            .map(|at| labels.get(*at as usize).map(|label| (*label).to_owned()))
            .collect(),
        _ => None,
    }
}

/// A Rust row type as a grid's rows. Derive it with `grid-derive`.
pub trait GridRow: Sized {
    /// The columns, one per field, in order.
    fn columns() -> Vec<ColumnSpec>;
    /// The row's values, one per column.
    fn values(&self) -> Vec<Value>;
    /// The row back from its values; `None` when a value does not fit
    /// its field.
    fn from_values(values: &[Value]) -> Option<Self>;
    /// The columns a grid starts with hidden.
    fn hidden() -> Vec<ColumnId> {
        Vec::new()
    }
}

/// Why rows could not become a table: the row, counted from 0, and the
/// reason; no row for the columns themselves.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct RowError {
    /// The row refused, or `None` when the columns were.
    pub row: Option<usize>,
    /// Why.
    pub error: SourceError,
}

impl fmt::Display for RowError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.row {
            Some(row) => write!(f, "row {row}: {}", self.error),
            None => write!(f, "the columns: {}", self.error),
        }
    }
}

impl std::error::Error for RowError {}

impl Table {
    /// A table of rows of a Rust type: its columns, then each row under
    /// a new ID. Refused, with the row, when one breaks a limit, such
    /// as a cell too large, or when there are more columns than the
    /// limit.
    pub fn from_rows<'a, R: GridRow + 'a>(
        rows: impl IntoIterator<Item = &'a R>,
    ) -> Result<Table, RowError> {
        let mut table =
            Table::try_new(R::columns()).map_err(|error| RowError { row: None, error })?;
        for (at, row) in rows.into_iter().enumerate() {
            table.push(&row.values()).map_err(|error| RowError { row: Some(at), error })?;
        }
        Ok(table)
    }

    /// The rows read back as a Rust type, in order, each with its ID;
    /// `None` for a row whose values no longer fit, as after a column
    /// was retyped.
    pub fn rows_as<R: GridRow>(&self) -> Vec<(RowId, Option<R>)> {
        (0..self.len())
            .filter_map(|at| Some((self.row_id(at)?, R::from_values(&self.row(at)))))
            .collect()
    }
}
