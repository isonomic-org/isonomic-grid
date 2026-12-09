// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_core::{ColumnSpec, ColumnType, Format, Limits, SourceError, Table, Value};

use crate::read_delimited;
use crate::text::parse_value;

/// The narrowest type every non-empty field of a column fits.
pub fn infer_type<'a>(fields: impl Iterator<Item = &'a str> + Clone) -> ColumnType {
    let candidates = [
        ColumnType::Int,
        ColumnType::Float,
        ColumnType::Bool,
        ColumnType::Date,
        ColumnType::DateTime,
    ];
    let filled = || fields.clone().filter(|field| !field.trim().is_empty());
    if filled().next().is_none() {
        return ColumnType::Text;
    }
    for ty in candidates {
        let spec = ColumnSpec::new("", "", ty);
        if filled().all(|field| parse_value(field, &spec).is_ok()) {
            return ty;
        }
    }
    ColumnType::Text
}

/// The places a field writes after its decimal point, when it is a
/// number in plain notation (an optional sign, digits, one point);
/// `None` for anything else, such as `1e3` or `inf`.
fn written_places(field: &str) -> Option<usize> {
    let field = field.trim();
    let unsigned = field.strip_prefix(['-', '+']).unwrap_or(field);
    let (whole, fraction) = unsigned.split_once('.').unwrap_or((unsigned, ""));
    let digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    (!(whole.is_empty() && fraction.is_empty()) && digits(whole) && digits(fraction))
        .then_some(fraction.len())
}

/// The most places an inferred float column shows: more than a float
/// holds would show digits that were never written.
const MAX_PLACES: usize = 15;

/// The format an inferred column shows its values with. A float column
/// whose fields write decimal places shows every value with as many
/// places as the field that writes the most (at most 15, past which a
/// float would show digits it does not hold), ungrouped, so `1250.50`
/// beside `89.9` reads `1250.50` and `89.90`. Every other
/// column, and a float column written without places, is plain. The
/// format changes only what is shown: the values, their order and
/// their export are those of the plain floats.
pub fn infer_format<'a>(fields: impl Iterator<Item = &'a str>, ty: ColumnType) -> Format {
    if ty != ColumnType::Float {
        return Format::Plain;
    }
    let places = fields.filter_map(written_places).max().unwrap_or(0);
    match u8::try_from(places.min(MAX_PLACES)) {
        Ok(decimals) if decimals > 0 => Format::Number { decimals, grouped: false },
        _ => Format::Plain,
    }
}

/// Reads delimited text with a header row into a table, inferring
/// each column's type. Rows past the row limit are an error; short
/// rows are padded with nulls and long rows are cut.
pub fn import_delimited(text: &str, delimiter: char, limits: Limits) -> Result<Table, SourceError> {
    let mut rows = read_delimited(text, delimiter).into_iter();
    let header = rows.next().unwrap_or_default();
    let rows: Vec<Vec<String>> = rows.collect();
    let mut specs = Vec::new();
    for (index, title) in header.iter().enumerate().take(limits.columns) {
        let fields = rows.iter().map(move |row| row.get(index).map_or("", String::as_str));
        let title = if title.trim().is_empty() {
            format!("Column {}", index + 1)
        } else {
            title.trim().to_owned()
        };
        let ty = infer_type(fields.clone());
        let spec =
            ColumnSpec::new(&format!("c{index}"), &title, ty).format(infer_format(fields, ty));
        specs.push(spec);
    }
    let mut table = Table::with_limits(specs, limits);
    for row in rows {
        let values: Vec<Value> = table
            .specs()
            .iter()
            .enumerate()
            .map(|(index, spec)| {
                parse_value(row.get(index).map_or("", String::as_str), spec).unwrap_or(Value::Null)
            })
            .collect();
        table.push(&values)?;
    }
    Ok(table)
}
