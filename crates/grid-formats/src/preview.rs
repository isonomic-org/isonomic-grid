// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Columns generated from the data: a preview of delimited text whose
//! types can be changed before it loads, and tables from keyed records.

use grid_core::{ColumnId, ColumnSpec, ColumnType, Limits, SourceError, Table, Value};

use crate::delimited::read_import;
use crate::infer::{InferOptions, Inferred, infer_column, inferred_spec, unique_titles};
use crate::{format_value, infer_format, parse_value};

/// One column of an [`ImportPreview`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PreviewColumn {
    /// The column to be made: ID `c0`, `c1`, …, a distinct title, and
    /// its type (inferred, or as the user set it).
    pub spec: ColumnSpec,
    /// The type inferred from the sample.
    pub inferred: ColumnType,
    /// Whether the user set the type; such a column keeps it on load.
    pub chosen: bool,
}

/// Delimited text read far enough to show the columns that would be
/// made and their inferred types, which the user may change before
/// the text is loaded ([`ImportPreview::load`]).
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct ImportPreview {
    /// The columns, in order.
    pub columns: Vec<PreviewColumn>,
    /// How many rows the types were inferred from.
    pub sampled: usize,
    /// How many data rows the text holds.
    pub rows: usize,
    /// Header fields past the column limit, left out.
    pub dropped: usize,
    /// Whether `rows` counts every row of the text: false for a
    /// preview of the head of a longer text
    /// ([`preview_delimited_head`]), where it counts the head's.
    pub rows_known: bool,
}

/// A column whose inferred type a later field did not fit.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Downgrade {
    /// The column.
    pub column: ColumnId,
    /// The type inferred from the sample.
    pub from: ColumnType,
    /// The type it was loaded as: text when it was inferred; when the
    /// user chose the type, it stays, and the fields are left empty.
    pub to: ColumnType,
    /// How many fields did not fit.
    pub fields: usize,
}

/// A loaded preview: the table and the columns that changed on load.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct Loaded {
    /// The table.
    pub table: Table,
    /// Columns a field past the sample did not fit, in column order.
    pub downgraded: Vec<Downgrade>,
}

/// Previews delimited text with a header line: a column for every
/// field of the widest line, up to the column limit (the rest are
/// counted in [`ImportPreview::dropped`]), titled by
/// [`crate::unique_titles`], typed by [`crate::infer_column`] over at
/// most `options.sample_rows` rows.
pub fn preview_delimited(
    text: &str,
    delimiter: char,
    options: &InferOptions,
    limits: Limits,
) -> ImportPreview {
    let (header, rows, width) = read_import(text, delimiter, true);
    let header = header.unwrap_or_default();
    let kept = width.min(limits.columns);
    let given: Vec<Option<&str>> = (0..kept).map(|at| header.get(at).map(String::as_str)).collect();
    let titles = unique_titles(&given);
    let sampled = rows.len().min(options.sample_rows.max(1));
    let columns = titles
        .iter()
        .enumerate()
        .map(|(index, title)| {
            let fields = rows.iter().map(move |row| row.get(index).map_or("", String::as_str));
            let inferred = infer_column(fields.clone(), options);
            let format = infer_format(fields.take(sampled), inferred.ty);
            let spec = inferred_spec(&format!("c{index}"), title, &inferred).format(format);
            PreviewColumn { spec, inferred: inferred.ty, chosen: false }
        })
        .collect();
    ImportPreview { columns, sampled, rows: rows.len(), dropped: width - kept, rows_known: true }
}

/// Previews delimited text from its head alone, as a host reads the
/// first bytes of a big file and no more: with `complete` false, the
/// head is cut after its last whole record (a line break outside
/// quotes, [`whole_records`]) and the preview's `rows` counts the
/// rows of that head (`rows_known` is false). With `complete`, as
/// [`preview_delimited`]. The text is then loaded whole with
/// [`ImportPreview::load`].
///
/// ```
/// use grid_core::{ColumnType, Limits};
/// use grid_formats::{InferOptions, preview_delimited_head};
///
/// // The first bytes of a longer file, cut inside a record.
/// let head = "n,name\n1,ada\n2,\"grace\nhopper\"\n3,al";
/// let preview = preview_delimited_head(head, false, ',', &InferOptions::new(), Limits::default());
/// assert_eq!(preview.columns[0].spec.ty, ColumnType::Int);
/// assert_eq!((preview.rows, preview.rows_known), (2, false));
/// ```
pub fn preview_delimited_head(
    head: &str,
    complete: bool,
    delimiter: char,
    options: &InferOptions,
    limits: Limits,
) -> ImportPreview {
    let text = if complete { head } else { whole_records(head) };
    let mut preview = preview_delimited(text, delimiter, options, limits);
    preview.rows_known = complete;
    preview
}

/// The fields of the first `most` data rows of delimited text with a
/// header line, as written, for a preview to show. Only as much of
/// the text is read as those rows take.
///
/// ```
/// let rows = grid_formats::preview_rows("n,name\n1,ada\n2,\"grace\nhopper\"\n3,alan\n", ',', 2);
/// assert_eq!(rows, vec![vec!["1", "ada"], vec!["2", "grace\nhopper"]]);
/// ```
pub fn preview_rows(text: &str, delimiter: char, most: usize) -> Vec<Vec<String>> {
    // The header, the rows, and a margin for blank lines.
    let wanted = most.saturating_mul(2).saturating_add(2);
    let (mut quoted, mut records, mut end) = (false, 0, text.len());
    for (at, byte) in text.bytes().enumerate() {
        match byte {
            b'"' => quoted = !quoted,
            b'\n' if !quoted => {
                records += 1;
                if records >= wanted {
                    end = at + 1;
                    break;
                }
            }
            _ => {}
        }
    }
    let (_, mut rows, _) = read_import(&text[..end], delimiter, true);
    rows.truncate(most);
    rows
}

/// The longest start of `text` that ends after a whole record: after
/// its last line break outside double quotes, or all of it when it
/// ends in one. Empty when no record ends in it.
///
/// ```
/// assert_eq!(grid_formats::whole_records("a,b\n1,\"x\ny\"\n2,"), "a,b\n1,\"x\ny\"\n");
/// assert_eq!(grid_formats::whole_records("no line break"), "");
/// ```
pub fn whole_records(text: &str) -> &str {
    let mut quoted = false;
    let mut end = 0;
    for (at, byte) in text.bytes().enumerate() {
        match byte {
            b'"' => quoted = !quoted,
            b'\n' if !quoted => end = at + 1,
            _ => {}
        }
    }
    &text[..end]
}

impl ImportPreview {
    /// Sets a column's type, as the user chose it; its format becomes
    /// plain. Choice labels are kept for a choice column. False when
    /// there is no column at `index`.
    pub fn set_type(&mut self, index: usize, ty: ColumnType) -> bool {
        let Some(column) = self.columns.get_mut(index) else { return false };
        let choices = if ty == ColumnType::Choice { column.spec.choices.clone() } else { vec![] };
        let mut spec = ColumnSpec::new(column.spec.id.as_str(), &column.spec.title, ty);
        spec.choices = choices;
        column.spec = spec;
        column.chosen = true;
        true
    }

    /// Loads the text this preview was made from into a table. Every
    /// field is checked: a column whose inferred type a field does not
    /// fit is loaded as text, with the count of such fields; a column
    /// whose type the user chose keeps it and leaves such fields empty,
    /// again with a count. Rows past the row limit are an error.
    pub fn load(&self, text: &str, delimiter: char, limits: Limits) -> Result<Loaded, SourceError> {
        let (_, rows, _) = read_import(text, delimiter, true);
        let mut specs = Vec::with_capacity(self.columns.len());
        let mut downgraded = Vec::new();
        for (index, column) in self.columns.iter().enumerate() {
            let bad =
                rows.iter().filter(|row| parse_value(field(row, index), &column.spec).is_err());
            let fields = bad.count();
            let mut spec = column.spec.clone();
            if fields > 0 && !column.chosen {
                spec = ColumnSpec::new(spec.id.as_str(), &spec.title, ColumnType::Text);
            }
            if fields > 0 {
                let to = spec.ty;
                downgraded.push(Downgrade {
                    column: spec.id.clone(),
                    from: column.inferred,
                    to,
                    fields,
                });
            }
            specs.push(spec);
        }
        let mut table = Table::try_with_limits(specs, limits)?;
        for row in &rows {
            let values: Vec<Value> = table
                .specs()
                .iter()
                .enumerate()
                .map(|(index, spec)| parse_value(field(row, index), spec).unwrap_or(Value::Null))
                .collect();
            table.push(&values)?;
        }
        Ok(Loaded { table, downgraded })
    }
}

/// The field at `index` of a line, empty past its end.
fn field(row: &[String], index: usize) -> &str {
    row.get(index).map_or("", String::as_str)
}

/// The type a value is stored as, when it is one inference names.
fn value_type(value: &Value) -> ColumnType {
    match value {
        Value::Bool(_) => ColumnType::Bool,
        Value::Int(_) => ColumnType::Int,
        Value::Float(_) => ColumnType::Float,
        Value::Decimal(_) => ColumnType::Decimal,
        Value::Date(_) => ColumnType::Date,
        Value::DateTime(_) => ColumnType::DateTime,
        Value::Duration(_) => ColumnType::Duration,
        _ => ColumnType::Text,
    }
}

/// The narrowest type that holds every value: their one type when
/// they share it, a float for integers and floats, a decimal for
/// integers and decimals, else text. No value: text.
fn common_type<'a>(values: impl Iterator<Item = &'a Value>) -> ColumnType {
    let mut common: Option<ColumnType> = None;
    for ty in values.filter(|value| !value.is_null()).map(value_type) {
        common = Some(match (common, ty) {
            (None, ty) => ty,
            (Some(a), b) if a == b => a,
            (Some(ColumnType::Int), ColumnType::Float)
            | (Some(ColumnType::Float), ColumnType::Int) => ColumnType::Float,
            (Some(ColumnType::Int), ColumnType::Decimal)
            | (Some(ColumnType::Decimal), ColumnType::Int) => ColumnType::Decimal,
            _ => return ColumnType::Text,
        });
    }
    common.unwrap_or(ColumnType::Text)
}

/// A value as a column of type `ty` holds it: kept when it is of that
/// type, else written as text and read back as `ty`.
fn convert(value: &Value, spec: &ColumnSpec) -> Value {
    if value.is_null() || value_type(value) == spec.ty && spec.ty != ColumnType::Text {
        return value.clone();
    }
    if let Value::Text(_) = value {
        return value.clone();
    }
    let own = ColumnSpec::new("", "", value_type(value));
    let text = match value {
        Value::Choice(_) | Value::Choices(_) | Value::Ref(_) => format!("{value:?}"),
        Value::Json(text) | Value::Custom(text) => text.to_string(),
        _ => format_value(value, &own),
    };
    parse_value(&text, spec).unwrap_or_else(|_| Value::text(&text))
}

/// A table whose columns are generated from keyed records, such as
/// rows built in code with no schema. Each key, in the order first
/// seen, becomes a column (ID `c0`, `c1`, …), titled by the key (a
/// blank key `Column n`, a repeated title made distinct by
/// [`crate::unique_titles`]); a key repeated within one record keeps
/// its last value. Its type is the one its non-null values share; a
/// float for integers and floats; a decimal for integers and decimals;
/// else text, each value written as text. A record without a key is
/// null there. More keys than the column limit, or records past the
/// row limit, are an error.
pub fn table_from_records(
    records: &[Vec<(&str, Value)>],
    limits: Limits,
) -> Result<Table, SourceError> {
    let mut keys: Vec<&str> = Vec::new();
    for record in records {
        for (key, _) in record {
            if !keys.contains(key) {
                keys.push(key);
            }
        }
    }
    if keys.len() > limits.columns {
        return Err(SourceError::Limit("columns"));
    }
    let lookup = |record: &'_ Vec<(&str, Value)>, key: &str| -> Option<Value> {
        record.iter().rev().find(|(k, _)| *k == key).map(|(_, value)| value.clone())
    };
    let given: Vec<Option<&str>> = keys.iter().map(|key| Some(*key)).collect();
    let titles = unique_titles(&given);
    let specs: Vec<ColumnSpec> = keys
        .iter()
        .zip(&titles)
        .enumerate()
        .map(|(index, (key, title))| {
            let values: Vec<Value> = records.iter().filter_map(|r| lookup(r, key)).collect();
            let inferred = Inferred { ty: common_type(values.iter()), choices: Vec::new() };
            inferred_spec(&format!("c{index}"), title, &inferred)
        })
        .collect();
    let mut table = Table::try_with_limits(specs, limits)?;
    for record in records {
        let values: Vec<Value> = keys
            .iter()
            .zip(table.specs())
            .map(|(key, spec)| lookup(record, key).map_or(Value::Null, |v| convert(&v, spec)))
            .collect();
        table.push(&values)?;
    }
    Ok(table)
}
