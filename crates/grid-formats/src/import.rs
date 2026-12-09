// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::HashSet;

use grid_core::{ColumnSpec, ColumnType, Format, Limits, SourceError, Table, Value, fold};

use crate::delimited::read_import;
use crate::text::parse_value;

/// An integer in plain notation: an optional sign and digits.
fn plain_integer(field: &str) -> bool {
    let unsigned = field.strip_prefix(['-', '+']).unwrap_or(field);
    !unsigned.is_empty() && unsigned.bytes().all(|b| b.is_ascii_digit())
}

/// The narrowest type every non-empty field of a column fits:
/// integer, float, yes-or-no, date, date-time, else text. An integer
/// too long for 64 bits is never made a float, which would lose its
/// digits: such a column is a decimal when every field is a number in
/// plain notation that a decimal holds, else text. A float field
/// writes a digit, so `nan`, `inf` and `Infinity` stay text.
pub fn infer_type<'a>(fields: impl Iterator<Item = &'a str> + Clone) -> ColumnType {
    let filled = || fields.clone().map(str::trim).filter(|field| !field.is_empty());
    if filled().next().is_none() {
        return ColumnType::Text;
    }
    let fits = |ty: ColumnType| {
        let spec = ColumnSpec::new("", "", ty);
        filled().all(|field| parse_value(field, &spec).is_ok())
    };
    if fits(ColumnType::Int) {
        return ColumnType::Int;
    }
    let long = filled().any(|field| plain_integer(field) && field.parse::<i64>().is_err());
    if long {
        let plain = filled().all(|field| written_places(field).is_some());
        return if plain && fits(ColumnType::Decimal) {
            ColumnType::Decimal
        } else {
            ColumnType::Text
        };
    }
    let has_digit = || filled().all(|field| field.bytes().any(|b| b.is_ascii_digit()));
    if has_digit() && fits(ColumnType::Float) {
        return ColumnType::Float;
    }
    for ty in [ColumnType::Bool, ColumnType::Date, ColumnType::DateTime] {
        if fits(ty) {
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

/// The titles of imported columns, each given as its text (if any)
/// and its position. Text, trimmed, is kept as it is. A column with
/// none is titled by its position, counting from 1 (`Column 3`); when
/// another column already has that title, ignoring case and accents,
/// it takes the first free one of `Column 3 2`, `Column 3 3` and so
/// on, so a title made up never repeats one in the file.
pub(crate) fn titles(given: Vec<(Option<&str>, usize)>) -> Vec<String> {
    let given: Vec<(Option<&str>, usize)> = given
        .into_iter()
        .map(|(text, at)| (text.map(str::trim).filter(|text| !text.is_empty()), at))
        .collect();
    let mut taken: HashSet<String> = given.iter().filter_map(|(text, _)| text.map(fold)).collect();
    given
        .into_iter()
        .map(|(text, at)| match text {
            Some(text) => text.to_owned(),
            None => {
                let base = format!("Column {}", at.saturating_add(1));
                let mut title = base.clone();
                let mut suffix = 2usize;
                while taken.contains(&fold(&title)) {
                    title = format!("{base} {suffix}");
                    suffix = suffix.saturating_add(1);
                }
                taken.insert(fold(&title));
                title
            }
        })
        .collect()
}

/// Reads delimited text with a header row into a table, inferring
/// each column's type. There is a column for every field of the
/// widest line: one past the header, or under an empty header, is
/// titled by its position, made unique among the titles. More
/// columns than the column limit, or rows past the row limit, are an
/// error. Short rows are padded with nulls. Blank lines are skipped,
/// except in text one column wide, where each is a row with an empty
/// cell.
pub fn import_delimited(text: &str, delimiter: char, limits: Limits) -> Result<Table, SourceError> {
    let (header, rows, width) = read_import(text, delimiter, true);
    let header = header.unwrap_or_default();
    if width > limits.columns {
        return Err(SourceError::Limit("columns"));
    }
    let given = (0..width).map(|index| (header.get(index).map(String::as_str), index));
    let titles = titles(given.collect());
    let mut specs = Vec::with_capacity(width);
    for (index, title) in titles.into_iter().enumerate() {
        let fields = rows.iter().map(move |row| row.get(index).map_or("", String::as_str));
        let ty = infer_type(fields.clone());
        let spec =
            ColumnSpec::new(&format!("c{index}"), &title, ty).format(infer_format(fields, ty));
        specs.push(spec);
    }
    let mut table = Table::try_with_limits(specs, limits)?;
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
