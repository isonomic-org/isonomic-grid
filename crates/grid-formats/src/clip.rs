// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The typed clipboard payload: copied cells as values with their
//! columns' types, formats and choices, carried beside the plain text
//! so a paste into a grid keeps them exactly instead of reading the
//! text again.

use std::fmt;
use std::marker::PhantomData;
use std::sync::Arc;

use grid_core::limits::{MAX_EXPORT_ROWS, MAX_PASTE_BYTES};
use grid_core::{ColumnId, ColumnSpec, ColumnType, Format, Limits, Value, fold};
use serde::de::{DeserializeSeed, Deserializer, Error as _, SeqAccess, Visitor};
use serde::{Deserialize, Serialize};

use crate::{ParseError, format_value, parse_value};

/// What a payload says it is, so other data on a clipboard is not
/// mistaken for one.
pub const CLIP_KIND: &str = "isonomic-grid/cells";

/// The payload's layout version. A payload of another version is not
/// read, and the paste falls back to the text.
pub const CLIP_VERSION: u32 = 1;

/// A copied column: what a value needs to be read in another grid.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClipColumn {
    /// The column's ID where it was copied.
    pub id: ColumnId,
    /// Its title.
    pub title: String,
    /// What it holds.
    pub ty: ColumnType,
    /// How its numbers were shown.
    #[serde(default)]
    pub format: Format,
    /// Its choice labels, by index; choices are pasted by label.
    #[serde(default)]
    pub choices: Vec<String>,
}

impl ClipColumn {
    /// The column as a declaration, for reading and writing its values.
    pub fn spec(&self) -> ColumnSpec {
        let mut spec = ColumnSpec::new(self.id.as_str(), &self.title, self.ty);
        spec.format = self.format.clone();
        spec.choices = self.choices.clone();
        spec
    }
}

impl From<&ColumnSpec> for ClipColumn {
    fn from(spec: &ColumnSpec) -> Self {
        Self {
            id: spec.id.clone(),
            title: spec.title.clone(),
            ty: spec.ty,
            format: spec.format.clone(),
            choices: spec.choices.clone(),
        }
    }
}

/// Copied cells: a rectangle of values, one line per row, one value
/// per column, in the order copied.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Clip {
    /// The columns copied, left to right.
    pub columns: Vec<ClipColumn>,
    /// The rows copied, top to bottom; each holds a value per column.
    pub rows: Vec<Vec<Value>>,
}

/// Why a payload was not read. A paste then falls back to the text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClipError(pub String);

impl fmt::Display for ClipError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for ClipError {}

/// One value on the wire. Floats and decimals travel as their exact
/// text, which every number, not-a-number and infinity survives.
#[derive(Serialize, Deserialize)]
enum Cell {
    Null,
    Bool(bool),
    Int(i64),
    Float(String),
    Decimal(String),
    Text(Arc<str>),
    Date(i32),
    DateTime(i64),
    Duration(i64),
    Choice(u32),
    Choices(Vec<u32>),
    Ref(u64),
    Json(Arc<str>),
    Bytes(Arc<[u8]>),
    Custom(Arc<str>),
}

#[derive(Serialize, Deserialize)]
struct Wire {
    kind: String,
    version: u32,
    /// A fingerprint of the text copied with the payload.
    text: String,
    #[serde(deserialize_with = "capped_columns")]
    columns: Vec<ClipColumn>,
    #[serde(deserialize_with = "capped_rows")]
    rows: Vec<Vec<Cell>>,
}

/// Why a payload past a cap is refused, while it is read.
const OUT_OF_BOUNDS: &str = "the payload's size is out of bounds";

/// Reads a list of at most `most` items with `item`, refusing a
/// longer one as soon as it reaches past the cap, so a payload past
/// it costs no memory for the items it would not keep.
#[derive(Clone, Copy)]
struct Capped<S> {
    most: usize,
    item: S,
}

impl<'de, S: DeserializeSeed<'de> + Clone> DeserializeSeed<'de> for Capped<S> {
    type Value = Vec<S::Value>;

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<Self::Value, D::Error> {
        deserializer.deserialize_seq(self)
    }
}

impl<'de, S: DeserializeSeed<'de> + Clone> Visitor<'de> for Capped<S> {
    type Value = Vec<S::Value>;

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "a list of at most {} items", self.most)
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut out = Vec::new();
        while let Some(item) = seq.next_element_seed(self.item.clone())? {
            if out.len() >= self.most {
                return Err(A::Error::custom(OUT_OF_BOUNDS));
            }
            out.push(item);
        }
        Ok(out)
    }
}

fn capped_columns<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<ClipColumn>, D::Error> {
    Capped { most: Limits::default().columns, item: PhantomData }.deserialize(d)
}

/// At most as many rows as one copy takes, each at most as wide as
/// the column limit.
fn capped_rows<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Vec<Cell>>, D::Error> {
    let row = Capped { most: Limits::default().columns, item: PhantomData };
    Capped { most: MAX_EXPORT_ROWS, item: row }.deserialize(d)
}

fn to_cell(value: &Value) -> Cell {
    let exact = |ty| format_value(value, &ColumnSpec::new("", "", ty));
    match value {
        Value::Null => Cell::Null,
        Value::Bool(v) => Cell::Bool(*v),
        Value::Int(v) => Cell::Int(*v),
        Value::Float(_) => Cell::Float(exact(ColumnType::Float)),
        Value::Decimal(_) => Cell::Decimal(exact(ColumnType::Decimal)),
        Value::Text(v) => Cell::Text(v.clone()),
        Value::Date(v) => Cell::Date(*v),
        Value::DateTime(v) => Cell::DateTime(*v),
        Value::Duration(v) => Cell::Duration(*v),
        Value::Choice(v) => Cell::Choice(*v),
        Value::Choices(v) => Cell::Choices(v.clone()),
        Value::Ref(v) => Cell::Ref(*v),
        Value::Json(v) => Cell::Json(v.clone()),
        Value::Bytes(v) => Cell::Bytes(v.clone()),
        Value::Custom(v) => Cell::Custom(v.clone()),
    }
}

fn from_cell(cell: Cell) -> Option<Value> {
    let exact = |text: &str, ty| parse_value(text, &ColumnSpec::new("", "", ty)).ok();
    Some(match cell {
        Cell::Null => Value::Null,
        Cell::Bool(v) => Value::Bool(v),
        Cell::Int(v) => Value::Int(v),
        Cell::Float(text) => exact(&text, ColumnType::Float).filter(|v| !v.is_null())?,
        Cell::Decimal(text) => exact(&text, ColumnType::Decimal).filter(|v| !v.is_null())?,
        Cell::Text(v) => Value::Text(v),
        Cell::Date(v) => Value::Date(v),
        Cell::DateTime(v) => Value::DateTime(v),
        Cell::Duration(v) => Value::Duration(v),
        Cell::Choice(v) => Value::Choice(v),
        Cell::Choices(v) => Value::Choices(v),
        Cell::Ref(v) => Value::Ref(v),
        Cell::Json(v) => Value::Json(v),
        Cell::Bytes(v) => Value::Bytes(v),
        Cell::Custom(v) => Value::Custom(v),
    })
}

/// A fingerprint of text: 64-bit FNV-1a, written in hexadecimal. It
/// ties a payload to the text copied with it, so a payload left over
/// beside newer text is not pasted.
fn fingerprint(text: &str) -> String {
    let hash = text.bytes().fold(0xcbf2_9ce4_8422_2325_u64, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(0x0000_0100_0000_01b3)
    });
    format!("{hash:016x}")
}

/// Whether a value is one its column holds: of the column's type, and
/// for choices, an index the column has.
fn fits(value: &Value, column: &ClipColumn) -> bool {
    let known = |index: &u32| (*index as usize) < column.choices.len();
    column.ty.accepts(value)
        && match value {
            Value::Choice(index) => known(index),
            Value::Choices(indices) => indices.iter().all(known),
            _ => true,
        }
}

impl Clip {
    /// The payload for this clip, tied to the text copied with it, or
    /// `None` when it would be larger than a paste may be.
    pub fn encode(&self, text: &str) -> Option<String> {
        let wire = Wire {
            kind: CLIP_KIND.to_owned(),
            version: CLIP_VERSION,
            text: fingerprint(text),
            columns: self.columns.clone(),
            rows: self.rows.iter().map(|row| row.iter().map(to_cell).collect()).collect(),
        };
        let payload = serde_json::to_string(&wire).ok()?;
        (payload.len() <= MAX_PASTE_BYTES).then_some(payload)
    }

    /// Reads a payload that came with `text`. It is refused when it is
    /// too large, not a payload of this version, made for other text,
    /// or not a rectangle of values its columns hold. Its bytes are
    /// checked before it is read, and its columns and rows while it is
    /// read: past the column limit or the rows one copy takes, reading
    /// stops there.
    pub fn decode(payload: &str, text: &str) -> Result<Self, ClipError> {
        let refuse = |why: &str| Err(ClipError(why.to_owned()));
        if payload.len() > MAX_PASTE_BYTES {
            return refuse("the payload is too large");
        }
        // The caps on columns and rows hold while the payload is
        // read, before any part of it past them is kept.
        let wire: Wire = serde_json::from_str(payload).map_err(|error| {
            let why = error.to_string();
            match why.starts_with(OUT_OF_BOUNDS) {
                true => ClipError(OUT_OF_BOUNDS.to_owned()),
                false => ClipError(format!("not a cell payload: {why}")),
            }
        })?;
        if wire.kind != CLIP_KIND || wire.version != CLIP_VERSION {
            return refuse("not a cell payload of this version");
        }
        if wire.text != fingerprint(text) {
            return refuse("the payload was copied with other text");
        }
        let width = wire.columns.len();
        if width == 0 || width > Limits::default().columns || wire.rows.len() > MAX_EXPORT_ROWS {
            return refuse(OUT_OF_BOUNDS);
        }
        let mut rows = Vec::with_capacity(wire.rows.len());
        for line in wire.rows {
            if line.len() != width {
                return refuse("the payload's rows are not all as wide as its columns");
            }
            let mut row = Vec::with_capacity(width);
            for (cell, column) in line.into_iter().zip(&wire.columns) {
                match from_cell(cell) {
                    Some(value) if fits(&value, column) => row.push(value),
                    _ => return refuse("a value in the payload does not fit its column"),
                }
            }
            rows.push(row);
        }
        Ok(Self { columns: wire.columns, rows })
    }

    /// How many columns the widest row holds.
    pub fn width(&self) -> usize {
        self.rows.iter().map(Vec::len).max().unwrap_or(0)
    }
}

/// A copied value, as a value of the column it is pasted into. A value
/// of the same type is kept as it is; choices are matched by label,
/// ignoring case and accents; integers become decimals exactly and
/// floats as `as f64` rounds them (exact up to 2^53, as a text paste
/// would read them). Anything else is read from its plain text form, as a paste
/// of text would be, and fails the same way.
pub fn clip_value(value: &Value, from: &ClipColumn, to: &ColumnSpec) -> Result<Value, ParseError> {
    let refuse = || ParseError { expected: to.ty, text: format_value(value, &from.spec()) };
    let label = |index: &u32| {
        let wanted = fold(from.choices.get(*index as usize).ok_or_else(refuse)?);
        let found = to.choices.iter().position(|known| fold(known) == wanted);
        found.map(|at| at as u32).ok_or_else(refuse)
    };
    match (value, to.ty) {
        (Value::Null, _) => Ok(Value::Null),
        (Value::Choice(index), ColumnType::Choice) => label(index).map(Value::Choice),
        (Value::Choice(index), ColumnType::Choices) => {
            label(index).map(|index| Value::Choices(vec![index]))
        }
        (Value::Choices(indices), ColumnType::Choices) => {
            indices.iter().map(label).collect::<Result<_, _>>().map(Value::Choices)
        }
        (Value::Int(v), ColumnType::Float) => Ok(Value::Float(*v as f64)),
        (Value::Int(v), ColumnType::Decimal) => {
            Ok(Value::Decimal(grid_core::Decimal { mantissa: i128::from(*v), scale: 0 }))
        }
        (Value::Choice(_) | Value::Choices(_), _) => {
            parse_value(&format_value(value, &from.spec()), to)
        }
        (value, ty) if from.ty == ty && ty.accepts(value) => Ok(value.clone()),
        _ => parse_value(&format_value(value, &from.spec()), to),
    }
}
