// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use serde::{Deserialize, Serialize};

use crate::rows::Slot;
use crate::{Rule, TextColumn, Value};

/// A column's stable name within its table.
#[derive(Clone, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct ColumnId(pub Arc<str>);

impl ColumnId {
    /// A column ID from its name.
    pub fn new(name: &str) -> Self {
        Self(Arc::from(name))
    }

    /// The name.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// What a column holds. Each type takes the [`Value`] variant of the
/// same name, and null.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum ColumnType {
    /// True or false.
    Bool,
    /// 64-bit signed integers.
    Int,
    /// 64-bit floating point numbers; integers are taken too.
    Float,
    /// Exact decimals ([`crate::Decimal`]).
    Decimal,
    /// Text, kept in a dictionary and compared by rank.
    Text,
    /// Days since 1970-01-01.
    Date,
    /// Microseconds since 1970-01-01T00:00:00Z, in UTC.
    DateTime,
    /// A span of time in microseconds.
    Duration,
    /// One of the column's [`ColumnSpec::choices`], by index.
    Choice,
    /// Any number of the column's choices, by index.
    Choices,
    /// A reference to a row in another table.
    Ref,
    /// A JSON document, as text.
    Json,
    /// Raw bytes.
    Bytes,
    /// A value of a type the host defines, as text.
    Custom,
}

impl ColumnType {
    /// Whether the type is a number: integer, float, decimal or
    /// duration. Numbers align right and add up in a summary.
    pub fn is_numeric(self) -> bool {
        matches!(self, Self::Int | Self::Float | Self::Decimal | Self::Duration)
    }

    /// Whether a non-null value belongs in a column of this type.
    pub fn accepts(self, value: &Value) -> bool {
        matches!(
            (self, value),
            (_, Value::Null)
                | (Self::Bool, Value::Bool(_))
                | (Self::Int, Value::Int(_))
                | (Self::Float, Value::Float(_) | Value::Int(_))
                | (Self::Decimal, Value::Decimal(_))
                | (Self::Text, Value::Text(_))
                | (Self::Date, Value::Date(_))
                | (Self::DateTime, Value::DateTime(_))
                | (Self::Duration, Value::Duration(_))
                | (Self::Choice, Value::Choice(_))
                | (Self::Choices, Value::Choices(_))
                | (Self::Ref, Value::Ref(_))
                | (Self::Json, Value::Json(_))
                | (Self::Bytes, Value::Bytes(_))
                | (Self::Custom, Value::Custom(_))
        )
    }
}

/// How a column's numbers are shown. Editing, copying and plain
/// export keep the plain text form, which reads back exactly.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Format {
    /// The plain text form.
    #[default]
    Plain,
    /// A fixed number of decimal places, with or without thousands
    /// separators.
    Number {
        /// Digits after the decimal point.
        decimals: u8,
        /// Whether thousands are separated.
        grouped: bool,
    },
    /// A grouped amount after a currency symbol.
    Currency {
        /// The symbol written before the amount, such as `$`.
        symbol: String,
        /// Digits after the decimal point.
        decimals: u8,
    },
    /// The value times one hundred, with a percent sign.
    Percent {
        /// Digits after the decimal point.
        decimals: u8,
    },
}

/// A column's declaration.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColumnSpec {
    /// The column's stable name; queries and edits name it.
    pub id: ColumnId,
    /// The title shown in the header.
    pub title: String,
    /// What the column holds.
    pub ty: ColumnType,
    /// The labels of a choice column, by index.
    pub choices: Vec<String>,
    /// Whether users may edit the column's cells.
    pub editable: bool,
    /// How numbers in the column are shown.
    #[serde(default)]
    pub format: Format,
    /// What the column accepts beyond its type, checked when a user
    /// sets a cell.
    #[serde(default)]
    pub rules: Vec<Rule>,
    /// The registered type a [`ColumnType::Custom`] column holds. A
    /// later version looks it up in a registry; until then it is only
    /// kept.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub type_name: Option<String>,
    /// How the column takes its width; the view's saved state
    /// overrides it.
    #[serde(default, skip_serializing_if = "crate::ColumnSizing::is_default")]
    pub sizing: crate::ColumnSizing,
    /// What the column holds, in plain text: shown with its title when
    /// the header is hovered, and given to assistive technology as the
    /// header's description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Whether rows may be sorted by the column. A query sorting by a
    /// column that may not is refused. On by default, and left out of
    /// the JSON when on.
    #[serde(default = "sortable_default", skip_serializing_if = "Clone::clone")]
    pub sortable: bool,
    /// Text in natural order: runs of digits sort as numbers, "item 2"
    /// before "item 10" ([`crate::natural_cmp`]). Sorting, groups,
    /// facets and order tests ("less than" and the rest) all follow
    /// it. Off by default and left out of the JSON when off.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub natural_order: bool,
    /// The registered [`Comparator`](crate::Comparator) the column
    /// sorts by, in place of its type's order. A name the table does
    /// not know makes a sort on the column fail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comparator: Option<String>,
    /// Another column whose values this one sorts by, such as a hidden
    /// weight for a status. Sorting follows that column's type and
    /// comparator; it is followed one step, never further.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort_by: Option<ColumnId>,
    /// The registered derivation the column's cells come from, read
    /// from other columns of the same row. Such a column is read-only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub derived: Option<crate::Derived>,
}

fn sortable_default() -> bool {
    true
}

impl ColumnSpec {
    /// An editable column in the plain format, with no choices and
    /// no rules.
    pub fn new(id: &str, title: &str, ty: ColumnType) -> Self {
        Self {
            id: ColumnId::new(id),
            title: title.to_owned(),
            ty,
            choices: Vec::new(),
            editable: true,
            format: Format::Plain,
            rules: Vec::new(),
            type_name: None,
            sizing: crate::ColumnSizing::default(),
            description: None,
            sortable: true,
            natural_order: false,
            comparator: None,
            sort_by: None,
            derived: None,
        }
    }

    /// Derives the column's cells with the derivation registered as
    /// `function` from the columns `inputs`, and makes it read-only.
    pub fn derived(mut self, function: &str, inputs: &[&str]) -> Self {
        self.derived = Some(crate::Derived::new(function, inputs));
        self.editable = false;
        self
    }

    /// Sorts the column with the comparator registered under `name`.
    pub fn comparator(mut self, name: &str) -> Self {
        self.comparator = Some(name.to_owned());
        self
    }

    /// Sorts the column by the values of the column `id`.
    pub fn sort_by(mut self, id: &str) -> Self {
        self.sort_by = Some(ColumnId::new(id));
        self
    }

    /// Whether rows may be sorted by the column.
    pub fn sortable(mut self, sortable: bool) -> Self {
        self.sortable = sortable;
        self
    }

    /// Sorts the column's text in natural order.
    pub fn natural_order(mut self) -> Self {
        self.natural_order = true;
        self
    }

    /// Describes the column in plain text.
    pub fn description(mut self, text: &str) -> Self {
        self.description = Some(text.to_owned());
        self
    }

    /// The width, in rems, the column starts at: its own, else its
    /// type's ([`crate::type_width`]), within its bounds.
    pub fn start_width(&self) -> f32 {
        self.sizing.start_or(crate::type_width(&self.ty))
    }

    /// Sets the column's starting width, in rems.
    pub fn width(mut self, rems: f32) -> Self {
        self.sizing.width = Some(rems);
        self
    }

    /// Makes the column flexible: it takes this share of the width the
    /// fixed columns leave.
    pub fn flex(mut self, factor: f32) -> Self {
        self.sizing.flex = Some(factor);
        self
    }

    /// Fits the column to its text when it is first shown.
    pub fn fit_content(mut self) -> Self {
        self.sizing.fit = true;
        self
    }

    /// Sets the narrowest the column can be, in rems.
    pub fn min_width(mut self, rems: f32) -> Self {
        self.sizing.min = Some(rems);
        self
    }

    /// Sets the widest the column can be, in rems.
    pub fn max_width(mut self, rems: f32) -> Self {
        self.sizing.max = Some(rems);
        self
    }

    /// Names the registered type a custom column holds.
    pub fn type_name(mut self, name: &str) -> Self {
        self.type_name = Some(name.to_owned());
        self
    }

    /// Adds a rule on the column's values.
    pub fn rule(mut self, rule: Rule) -> Self {
        self.rules.push(rule);
        self
    }

    /// Makes the column read-only, or editable again.
    pub fn read_only(mut self, read_only: bool) -> Self {
        self.editable = !read_only;
        self
    }

    /// Sets how the column's numbers are shown.
    pub fn format(mut self, format: Format) -> Self {
        self.format = format;
        self
    }

    /// Sets the labels of a choice column, by index.
    pub fn choices(mut self, labels: &[&str]) -> Self {
        self.choices = labels.iter().map(|label| (*label).to_owned()).collect();
        self
    }
}

/// One column's cells. The common types are stored as typed vectors;
/// a parallel validity vector marks nulls.
#[derive(Clone, Debug)]
pub enum Column {
    /// Booleans and their validity.
    Bool(Vec<bool>, Vec<bool>),
    /// Integers, and every type kept as one: dates, date-times,
    /// durations, choices and references.
    Int(Vec<i64>, Vec<bool>),
    /// Floats and their validity.
    Float(Vec<f64>, Vec<bool>),
    /// Text through a dictionary.
    Text(TextColumn),
    /// Every other type, value by value.
    Other(Vec<Value>),
}

impl Column {
    /// An empty column for a type.
    pub fn new(ty: ColumnType) -> Self {
        match ty {
            ColumnType::Bool => Self::Bool(Vec::new(), Vec::new()),
            ColumnType::Float => Self::Float(Vec::new(), Vec::new()),
            ColumnType::Text => Self::Text(TextColumn::default()),
            ColumnType::Int
            | ColumnType::Date
            | ColumnType::DateTime
            | ColumnType::Duration
            | ColumnType::Choice
            | ColumnType::Ref => Self::Int(Vec::new(), Vec::new()),
            _ => Self::Other(Vec::new()),
        }
    }

    /// The number of cells.
    pub fn len(&self) -> usize {
        match self {
            Self::Bool(_, valid) | Self::Int(_, valid) | Self::Float(_, valid) => valid.len(),
            Self::Text(text) => text.len(),
            Self::Other(values) => values.len(),
        }
    }

    /// Whether the column has no cells.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// Whether a cell is null; a row past the end is.
    pub fn is_null(&self, row: usize) -> bool {
        match self {
            Self::Bool(_, valid) | Self::Int(_, valid) | Self::Float(_, valid) => {
                !valid.get(row).copied().unwrap_or(false)
            }
            Self::Text(text) => !text.is_valid(row),
            Self::Other(values) => values.get(row).is_none_or(Value::is_null),
        }
    }

    /// The cell as a value of the column's declared type.
    pub fn get(&self, ty: ColumnType, row: usize) -> Value {
        if self.is_null(row) {
            return Value::Null;
        }
        match self {
            Self::Bool(data, _) => Value::Bool(data[row]),
            Self::Float(data, _) => Value::Float(data[row]),
            Self::Text(text) => Value::Text(text.get(row).clone()),
            Self::Other(values) => values[row].clone(),
            Self::Int(data, _) => {
                let v = data[row];
                match ty {
                    ColumnType::Date => Value::Date(v as i32),
                    ColumnType::DateTime => Value::DateTime(v),
                    ColumnType::Duration => Value::Duration(v),
                    ColumnType::Choice => Value::Choice(v as u32),
                    ColumnType::Ref => Value::Ref(v as u64),
                    _ => Value::Int(v),
                }
            }
        }
    }

    fn slot(value: &Value) -> i64 {
        match value {
            Value::Int(v) | Value::DateTime(v) | Value::Duration(v) => *v,
            Value::Date(v) => i64::from(*v),
            Value::Choice(v) => i64::from(*v),
            Value::Ref(v) => *v as i64,
            _ => 0,
        }
    }

    /// Writes a cell; `row == len` appends. The caller has checked
    /// the type and the index.
    pub(crate) fn put(&mut self, row: usize, value: &Value) {
        let present = !value.is_null();
        fn store<T: Clone>(
            data: &mut Vec<T>,
            valid: &mut Vec<bool>,
            row: usize,
            v: T,
            present: bool,
        ) {
            if row >= data.len() {
                data.push(v);
                valid.push(present);
            } else {
                data[row] = v;
                valid[row] = present;
            }
        }
        match self {
            Self::Bool(data, valid) => {
                store(data, valid, row, matches!(value, Value::Bool(true)), present);
            }
            Self::Int(data, valid) => store(data, valid, row, Self::slot(value), present),
            Self::Float(data, valid) => {
                store(data, valid, row, value.as_f64().unwrap_or(0.0), present);
            }
            Self::Text(text) => match value {
                Value::Text(new) => text.put(row, new, present),
                _ => text.put(row, &Arc::from(""), present),
            },
            Self::Other(values) => {
                if row >= values.len() {
                    values.push(value.clone());
                } else {
                    values[row] = value.clone();
                }
            }
        }
    }

    pub(crate) fn remove(&mut self, row: usize) {
        match self {
            Self::Bool(data, valid) => {
                data.remove(row);
                valid.remove(row);
            }
            Self::Int(data, valid) => {
                data.remove(row);
                valid.remove(row);
            }
            Self::Float(data, valid) => {
                data.remove(row);
                valid.remove(row);
            }
            Self::Text(text) => text.remove(row),
            Self::Other(values) => {
                values.remove(row);
            }
        }
    }
}

/// The cells of `data` and `valid` in a new order, with added rows'
/// cells made by `new`.
fn pick<T: Copy>(
    data: &[T],
    valid: &[bool],
    order: &[Slot],
    fresh: &[&Value],
    new: impl Fn(&Value) -> T,
) -> (Vec<T>, Vec<bool>) {
    let mut out = (Vec::with_capacity(order.len()), Vec::with_capacity(order.len()));
    for slot in order {
        match *slot {
            Slot::Old(row) => {
                out.0.push(data[row]);
                out.1.push(valid[row]);
            }
            Slot::New(at) => {
                out.0.push(new(fresh[at]));
                out.1.push(!fresh[at].is_null());
            }
        }
    }
    out
}

impl Column {
    /// The column with its rows in a new order: old rows by position,
    /// added rows from `fresh`, whose values the caller has checked.
    pub(crate) fn gather(self, order: &[Slot], fresh: &[&Value]) -> Self {
        match self {
            Self::Bool(data, valid) => {
                let (data, valid) =
                    pick(&data, &valid, order, fresh, |v| matches!(v, Value::Bool(true)));
                Self::Bool(data, valid)
            }
            Self::Int(data, valid) => {
                let (data, valid) = pick(&data, &valid, order, fresh, Self::slot);
                Self::Int(data, valid)
            }
            Self::Float(data, valid) => {
                let (data, valid) =
                    pick(&data, &valid, order, fresh, |v| v.as_f64().unwrap_or(0.0));
                Self::Float(data, valid)
            }
            Self::Text(text) => Self::Text(text.gather(order, fresh)),
            Self::Other(values) => Self::Other(
                order
                    .iter()
                    .map(|slot| match *slot {
                        Slot::Old(row) => values[row].clone(),
                        Slot::New(at) => fresh[at].clone(),
                    })
                    .collect(),
            ),
        }
    }
}
