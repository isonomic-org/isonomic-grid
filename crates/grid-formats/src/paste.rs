// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a paste brings: typed cells when the clipboard carries them,
//! otherwise tab-separated text, and the edits either one makes.

use grid_core::limits::MAX_PASTE_BYTES;
use grid_core::{ColumnSpec, Edit, RowId, Value};

use crate::delimited::read_pasted;
use crate::{Clip, ClipError, ParseError, clip_value, parse_value};

/// Lays pasted lines over target rows and columns. Fields land from
/// the top-left cell; extra lines with writable fields add rows;
/// read-only columns are stepped over. `read` turns the field at a
/// column offset into a value of the target column.
fn lay<F>(
    lines: &[Vec<F>],
    rows: &[RowId],
    columns: &[ColumnSpec],
    all_columns: &[ColumnSpec],
    read: impl Fn(&F, usize, &ColumnSpec) -> Result<Value, ParseError>,
) -> Result<Vec<Edit>, ParseError> {
    let mut edits = Vec::new();
    for (offset, line) in lines.iter().enumerate() {
        let cells = line.iter().zip(columns).enumerate().filter(|(_, (_, spec))| spec.editable);
        match rows.get(offset) {
            Some(row) => {
                for (at, (field, spec)) in cells {
                    let value = read(field, at, spec)?;
                    edits.push(Edit::SetCell { row: *row, column: spec.id.clone(), value });
                }
            }
            None => {
                let width = all_columns.len();
                let mut values = None;
                for (at, (field, spec)) in cells {
                    if let Some(to) = all_columns.iter().position(|known| known.id == spec.id) {
                        let row = values.get_or_insert_with(|| vec![Value::Null; width]);
                        row[to] = read(field, at, spec)?;
                    }
                }
                if let Some(values) = values {
                    edits.push(Edit::insert(values));
                }
            }
        }
    }
    Ok(edits)
}

/// Turns pasted fields into edits. Fields land on the target rows and
/// columns starting at the top-left cell; rows past the last target
/// row become new rows only if a field lands on an editable column.
/// A field that does not parse stops the paste.
pub fn paste_edits(
    fields: &[Vec<String>],
    rows: &[RowId],
    columns: &[ColumnSpec],
    all_columns: &[ColumnSpec],
) -> Result<Vec<Edit>, ParseError> {
    lay(fields, rows, columns, all_columns, |field, _, spec| parse_value(field, spec))
}

/// Turns copied cells into edits, laid out as [`paste_edits`] lays
/// fields. Each value is fitted to its target column by
/// [`clip_value`]; one that does not fit stops the paste.
pub fn clip_edits(
    clip: &Clip,
    rows: &[RowId],
    columns: &[ColumnSpec],
    all_columns: &[ColumnSpec],
) -> Result<Vec<Edit>, ParseError> {
    lay(&clip.rows, rows, columns, all_columns, |value, at, spec| match clip.columns.get(at) {
        Some(from) => clip_value(value, from, spec),
        None => Ok(Value::Null),
    })
}

/// What a paste brings.
#[derive(Clone, Debug, PartialEq)]
pub enum Pasted {
    /// Lines of text fields.
    Text(Vec<Vec<String>>),
    /// Copied cells with their types.
    Typed(Clip),
}

impl Pasted {
    /// Reads a clipboard: the typed payload when there is one that
    /// belongs to the text, otherwise the tab-separated text, read as
    /// [`read_delimited`](crate::read_delimited) reads it after dropping
    /// a blank last line. Text larger than a paste may be is refused; a
    /// payload that cannot be read is passed over.
    pub fn read(text: &str, payload: Option<&str>) -> Result<Self, ClipError> {
        if text.len() > MAX_PASTE_BYTES {
            return Err(ClipError("the pasted text is too large".to_owned()));
        }
        if let Some(clip) = payload.and_then(|payload| Clip::decode(payload, text).ok()) {
            return Ok(Self::Typed(clip));
        }
        Ok(Self::Text(read_pasted(text, '\t')))
    }

    /// Whether the paste came with types.
    pub fn is_typed(&self) -> bool {
        matches!(self, Self::Typed(_))
    }

    /// How many lines it holds.
    pub fn height(&self) -> usize {
        match self {
            Self::Text(fields) => fields.len(),
            Self::Typed(clip) => clip.rows.len(),
        }
    }

    /// How many fields its widest line holds.
    pub fn width(&self) -> usize {
        match self {
            Self::Text(fields) => fields.iter().map(Vec::len).max().unwrap_or(0),
            Self::Typed(clip) => clip.width(),
        }
    }

    /// Whether it is one field, which fills a larger selection.
    pub fn is_single(&self) -> bool {
        self.height() == 1 && self.width() == 1
    }

    /// Its first field repeated over `rows` lines of `columns` fields.
    pub fn filled(&self, rows: usize, columns: usize) -> Self {
        match self {
            Self::Text(fields) => {
                let field = fields.first().and_then(|line| line.first()).cloned();
                Self::Text(vec![vec![field.unwrap_or_default(); columns]; rows])
            }
            Self::Typed(clip) => {
                let value = clip.rows.first().and_then(|row| row.first()).cloned();
                let column = clip.columns.first().cloned();
                Self::Typed(Clip {
                    columns: column.map(|column| vec![column; columns]).unwrap_or_default(),
                    rows: vec![vec![value.unwrap_or(Value::Null); columns]; rows],
                })
            }
        }
    }

    /// The edits the paste makes, laid out from the top-left target.
    pub fn edits(
        &self,
        rows: &[RowId],
        columns: &[ColumnSpec],
        all_columns: &[ColumnSpec],
    ) -> Result<Vec<Edit>, ParseError> {
        match self {
            Self::Text(fields) => paste_edits(fields, rows, columns, all_columns),
            Self::Typed(clip) => clip_edits(clip, rows, columns, all_columns),
        }
    }
}
