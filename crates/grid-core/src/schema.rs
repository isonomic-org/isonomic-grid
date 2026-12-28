// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Schema operations on a table: adding, moving, retyping and deleting
//! a column, each by column ID, and what a retype would do to the
//! column's values before it runs.

use std::collections::HashMap;
use std::sync::Arc;

use crate::{Column, ColumnId, ColumnSpec, ColumnType, Format, RowId, SourceError, Table, Value};

/// What retyping a column would do to its values, counted before it
/// runs so the loss can be shown.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct RetypePreview {
    /// Values that convert to the new type.
    pub converted: usize,
    /// Values that do not, and would become empty.
    pub lost: usize,
    /// Cells that are empty already.
    pub empty: usize,
}

impl RetypePreview {
    /// A preview of so many converted, lost and empty cells.
    pub fn new(converted: usize, lost: usize, empty: usize) -> Self {
        Self { converted, lost, empty }
    }
}

/// A column's spec as `ty`: the same column with the new type, its
/// format plain unless the type is a number, and no registered type
/// name. Choice labels are kept.
pub fn retyped_spec(spec: &ColumnSpec, ty: ColumnType) -> ColumnSpec {
    let mut out = spec.clone();
    out.ty = ty;
    out.type_name = None;
    if !ty.is_numeric() {
        out.format = Format::Plain;
    }
    out
}

/// `value`, from a column declared as `from`, as a value of a column
/// declared as `to`; `None` when it does not convert. Null stays null.
///
/// Text reads numbers in their plain form, yes or no as `true`,
/// `false`, `yes`, `no`, `1` and `0` in any case, and choices by their
/// labels; numbers, yes or no, choices, JSON and host-typed values
/// write their plain text. A float becomes an integer only when it is
/// whole. A date becomes a date-time at midnight UTC and a date-time
/// the date it falls on in UTC; both write and read ISO 8601 text
/// (`2026-03-01`, `2026-03-01T09:30:00Z`, an offset such as `+02:00`,
/// or a date alone for midnight). Durations, references and bytes
/// convert only to their own type.
///
/// ```
/// use grid_core::{ColumnSpec, ColumnType, Value, convert_value};
/// let text = ColumnSpec::new("n", "N", ColumnType::Text);
/// let int = ColumnSpec::new("n", "N", ColumnType::Int);
/// assert_eq!(convert_value(&Value::text(" 12 "), &text, &int), Some(Value::Int(12)));
/// assert_eq!(convert_value(&Value::text("x"), &text, &int), None);
/// ```
pub fn convert_value(value: &Value, from: &ColumnSpec, to: &ColumnSpec) -> Option<Value> {
    use ColumnType as T;
    if value.is_null() {
        return Some(Value::Null);
    }
    if to.ty.accepts(value) && !matches!(to.ty, T::Choice | T::Choices) {
        return Some(match (to.ty, value) {
            (T::Float, Value::Int(v)) => Value::Float(*v as f64),
            _ => value.clone(),
        });
    }
    let text = |text: String| Some(Value::Text(Arc::from(text)));
    let label = |index: u32| from.choices.get(index as usize).cloned();
    let index_of = |name: &str| to.choices.iter().position(|c| c == name.trim()).map(|i| i as u32);
    match (value, to.ty) {
        (Value::Text(s), _) => from_text(s.trim(), to, index_of),
        (Value::Bool(b), T::Text) => text(b.to_string()),
        (Value::Bool(b), T::Int) => Some(Value::Int(i64::from(*b))),
        (Value::Bool(b), T::Float) => Some(Value::Float(f64::from(u8::from(*b)))),
        (Value::Int(v), T::Text) => text(v.to_string()),
        (Value::Int(0 | 1), T::Bool) => Some(Value::Bool(matches!(value, Value::Int(1)))),
        (Value::Int(v), T::Decimal) => {
            Some(Value::Decimal(crate::Decimal { mantissa: i128::from(*v), scale: 0 }))
        }
        (Value::Float(v), T::Text) if v.is_finite() => text(v.to_string()),
        (Value::Float(v), T::Int) => whole(*v).map(Value::Int),
        (Value::Float(v), T::Decimal) => decimal(&v.to_string()).map(Value::Decimal),
        (Value::Decimal(d), T::Text) => text(decimal_text(*d)),
        (Value::Decimal(d), T::Float) => Some(Value::Float(d.to_f64())),
        (Value::Decimal(d), T::Int) => decimal_text(*d).parse().ok().map(Value::Int),
        (Value::Choice(i), T::Text) => label(*i).and_then(text),
        (Value::Choice(i), T::Choice) => label(*i).and_then(|l| index_of(&l)).map(Value::Choice),
        (Value::Choice(i), T::Choices) => {
            label(*i).and_then(|l| index_of(&l)).map(|i| Value::Choices(vec![i]))
        }
        (Value::Choices(all), T::Text) => {
            let labels: Option<Vec<String>> = all.iter().map(|i| label(*i)).collect();
            labels.and_then(|labels| text(labels.join(", ")))
        }
        (Value::Choices(all), T::Choices) => {
            let moved: Option<Vec<u32>> =
                all.iter().map(|i| label(*i).and_then(|l| index_of(&l))).collect();
            moved.map(Value::Choices)
        }
        (Value::Choices(all), T::Choice) if all.len() == 1 => {
            label(all[0]).and_then(|l| index_of(&l)).map(Value::Choice)
        }
        (Value::Json(s) | Value::Custom(s), T::Text) => Some(Value::Text(s.clone())),
        (Value::Date(days), T::DateTime) => {
            i64::from(*days).checked_mul(crate::civil::DAY_MICROS).map(Value::DateTime)
        }
        (Value::DateTime(micros), T::Date) => {
            i32::try_from(micros.div_euclid(crate::civil::DAY_MICROS)).ok().map(Value::Date)
        }
        (Value::Date(days), T::Text) => text(crate::civil::date_text(*days)),
        (Value::DateTime(micros), T::Text) => text(crate::civil::datetime_text(*micros)),
        _ => None,
    }
}

fn from_text(s: &str, to: &ColumnSpec, index_of: impl Fn(&str) -> Option<u32>) -> Option<Value> {
    use ColumnType as T;
    if s.is_empty() {
        return None;
    }
    match to.ty {
        T::Text => Some(Value::text(s)),
        T::Int => s.parse().ok().map(Value::Int),
        T::Float => s.parse::<f64>().ok().filter(|v| v.is_finite()).map(Value::Float),
        T::Decimal => decimal(s).map(Value::Decimal),
        T::Bool => match s.to_lowercase().as_str() {
            "true" | "yes" | "1" => Some(Value::Bool(true)),
            "false" | "no" | "0" => Some(Value::Bool(false)),
            _ => None,
        },
        T::Choice => index_of(s).map(Value::Choice),
        T::Choices => {
            let all: Option<Vec<u32>> = s.split(',').map(&index_of).collect();
            all.map(Value::Choices)
        }
        T::Json => Some(Value::Json(Arc::from(s))),
        T::Date => crate::civil::parse_date(s)
            .or_else(|| {
                let micros = crate::civil::parse_datetime(s)?;
                i32::try_from(micros.div_euclid(crate::civil::DAY_MICROS)).ok()
            })
            .map(Value::Date),
        T::DateTime => crate::civil::parse_datetime(s).map(Value::DateTime),
        T::Custom => Some(Value::Custom(Arc::from(s))),
        _ => None,
    }
}

fn whole(v: f64) -> Option<i64> {
    // 2^63 as a float; every finite whole float below it in magnitude
    // fits.
    const LIMIT: f64 = 9_223_372_036_854_775_808.0;
    (v.is_finite() && v.fract() == 0.0 && v.abs() < LIMIT).then_some(v as i64)
}

/// A plain decimal from text such as `-12.50`.
fn decimal(s: &str) -> Option<crate::Decimal> {
    let (sign, digits) = match s.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, s.strip_prefix('+').unwrap_or(s)),
    };
    let (int, frac) = digits.split_once('.').unwrap_or((digits, ""));
    if int.is_empty() && frac.is_empty()
        || !int.chars().chain(frac.chars()).all(|c| c.is_ascii_digit())
        || frac.len() > 38
    {
        return None;
    }
    let mantissa: i128 = format!("{int}{frac}").parse().ok()?;
    Some(crate::Decimal { mantissa: mantissa.checked_mul(sign)?, scale: frac.len() as u8 })
}

fn decimal_text(d: crate::Decimal) -> String {
    let digits = d.mantissa.unsigned_abs().to_string();
    let scale = usize::from(d.scale);
    let sign = if d.mantissa < 0 { "-" } else { "" };
    if scale == 0 {
        return format!("{sign}{digits}");
    }
    let digits = format!("{digits:0>width$}", width = scale + 1);
    let (int, frac) = digits.split_at(digits.len() - scale);
    format!("{sign}{int}.{frac}")
}

impl Table {
    /// Adds a column before the column named, or at the end when that
    /// is `None` or not in the table, and returns its position. Rows
    /// named in `values` take those values, the rest are empty; rows no
    /// longer in the table are passed over. A column ID already there,
    /// a value not of the column's type, or a column past
    /// [`crate::Limits::columns`], is refused.
    pub fn add_column(
        &mut self,
        spec: ColumnSpec,
        before: Option<&ColumnId>,
        values: &[(RowId, Value)],
    ) -> Result<usize, SourceError> {
        if self.specs.len() >= self.limits.columns {
            return Err(SourceError::Limit("columns"));
        }
        if self.column_index(&spec.id).is_some() {
            return Err(SourceError::Refused("a column with this ID is already there"));
        }
        let column = self.build_column(&spec, values)?;
        let at = before.and_then(|id| self.column_index(id)).unwrap_or(self.specs.len());
        self.specs.insert(at, spec);
        self.columns.insert(at, column);
        self.derive_all();
        self.version += 1;
        Ok(at)
    }

    /// A column of `spec`'s type over every row, from `values` by row ID.
    fn build_column(
        &self,
        spec: &ColumnSpec,
        values: &[(RowId, Value)],
    ) -> Result<Column, SourceError> {
        let by_row: HashMap<RowId, &Value> = values.iter().map(|(row, v)| (*row, v)).collect();
        for value in by_row.values() {
            if !spec.ty.accepts(value) {
                return Err(SourceError::WrongType(spec.id.clone()));
            }
        }
        let mut column = Column::new(spec.ty);
        for (at, id) in self.ids.iter().enumerate() {
            column.put(at, by_row.get(id).copied().unwrap_or(&Value::Null));
        }
        Ok(column)
    }

    /// Removes a column and returns its spec, the column that followed
    /// it, and its non-empty values by row ID, so it can be put back.
    /// The last column is kept.
    #[allow(clippy::type_complexity)]
    pub fn delete_column(
        &mut self,
        id: &ColumnId,
    ) -> Result<(ColumnSpec, Option<ColumnId>, Vec<(RowId, Value)>), SourceError> {
        let at = self.column_index(id).ok_or(SourceError::UnknownColumn)?;
        if self.specs.len() == 1 {
            return Err(SourceError::Refused("a table keeps at least one column"));
        }
        let values = self.values_of(at);
        let spec = self.specs.remove(at);
        self.columns.remove(at);
        let before = self.specs.get(at).map(|spec| spec.id.clone());
        self.derive_all();
        self.version += 1;
        Ok((spec, before, values))
    }

    /// A column's non-empty values, by row ID.
    pub fn values_of(&self, column: usize) -> Vec<(RowId, Value)> {
        (0..self.len())
            .filter_map(|row| {
                let value = self.get(row, column);
                (!value.is_null()).then(|| (self.ids[row], value))
            })
            .collect()
    }

    /// Moves a column before another, or to the end, and returns the
    /// column it was before.
    pub fn move_column(
        &mut self,
        id: &ColumnId,
        before: Option<&ColumnId>,
    ) -> Result<Option<ColumnId>, SourceError> {
        let from = self.column_index(id).ok_or(SourceError::UnknownColumn)?;
        if before == Some(id) {
            return Err(SourceError::Refused("a column cannot go before itself"));
        }
        if let Some(before) = before
            && self.column_index(before).is_none()
        {
            return Err(SourceError::UnknownColumn);
        }
        let was = self.specs.get(from + 1).map(|spec| spec.id.clone());
        let spec = self.specs.remove(from);
        let column = self.columns.remove(from);
        let to = before.and_then(|id| self.column_index(id)).unwrap_or(self.specs.len());
        self.specs.insert(to, spec);
        self.columns.insert(to, column);
        self.version += 1;
        Ok(was)
    }

    /// What retyping a column to `spec` would do to its values.
    pub fn retype_preview(
        &self,
        id: &ColumnId,
        spec: &ColumnSpec,
    ) -> Result<RetypePreview, SourceError> {
        let at = self.column_index(id).ok_or(SourceError::UnknownColumn)?;
        let from = &self.specs[at];
        let mut preview = RetypePreview::default();
        for row in 0..self.len() {
            let value = self.get(row, at);
            if value.is_null() {
                preview.empty += 1;
            } else if convert_value(&value, from, spec).is_some() {
                preview.converted += 1;
            } else {
                preview.lost += 1;
            }
        }
        Ok(preview)
    }

    /// Gives a column a new declaration, its ID and place unchanged,
    /// and converts its values ([`convert_value`]); values that do not
    /// convert become empty. Rows named in `values` take those values
    /// instead, so an undo puts back what was there. Returns the old
    /// declaration and the old non-empty values by row ID.
    pub fn retype_column(
        &mut self,
        id: &ColumnId,
        spec: ColumnSpec,
        values: &[(RowId, Value)],
    ) -> Result<(ColumnSpec, Vec<(RowId, Value)>), SourceError> {
        let at = self.column_index(id).ok_or(SourceError::UnknownColumn)?;
        let mut spec = spec;
        spec.id = id.clone();
        let old = self.specs[at].clone();
        let given: HashMap<RowId, &Value> = values.iter().map(|(row, v)| (*row, v)).collect();
        let mut column = Column::new(spec.ty);
        for (row, rid) in self.ids.iter().enumerate() {
            let value = match given.get(rid) {
                Some(value) if spec.ty.accepts(value) => (*value).clone(),
                Some(_) => return Err(SourceError::WrongType(id.clone())),
                None => convert_value(&self.get(row, at), &old, &spec).unwrap_or(Value::Null),
            };
            column.put(row, &value);
        }
        let before = self.values_of(at);
        self.specs[at] = spec;
        self.columns[at] = column;
        self.derive_all();
        self.version += 1;
        Ok((old, before))
    }
}
