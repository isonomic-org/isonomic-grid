// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt::Write;

use grid_core::{ColumnSpec, Table, Value};

use crate::{format_value, write_delimited};

/// The file format of an export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExportFormat {
    Csv,
    Tsv,
    /// An array with one entry per row: an object keyed by column ID
    /// with headers, an array of values without.
    Json,
}

/// How to export.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportOptions {
    pub format: ExportFormat,
    /// A first line of column titles for delimited text; object keys
    /// for JSON.
    pub headers: bool,
}

/// Writes text as a JSON string, escaping what JSON requires.
fn json_string(out: &mut String, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            ch if u32::from(ch) < 0x20 => {
                let _ = write!(out, "\\u{:04x}", u32::from(ch));
            }
            ch => out.push(ch),
        }
    }
    out.push('"');
}

/// One value as JSON: numbers and yes-or-no as themselves, null as
/// null, everything else (a non-finite float included) as the text
/// [`format_value`] gives, which [`crate::parse_value`] reads back.
fn json_value(out: &mut String, value: &Value, spec: &ColumnSpec) {
    match value {
        Value::Null => out.push_str("null"),
        Value::Bool(v) => out.push_str(if *v { "true" } else { "false" }),
        Value::Int(v) => {
            let _ = write!(out, "{v}");
        }
        Value::Float(v) if v.is_finite() => {
            let _ = write!(out, "{v}");
        }
        Value::Decimal(_) => out.push_str(&format_value(value, spec)),
        other => json_string(out, &format_value(other, spec)),
    }
}

/// Exports the given table rows, in the order given, and the given
/// columns, as text. Rows and columns out of range are skipped.
pub fn export(table: &Table, rows: &[u32], columns: &[usize], options: ExportOptions) -> String {
    let columns: Vec<(usize, &ColumnSpec)> = columns
        .iter()
        .filter_map(|index| table.column(*index).map(|(spec, _)| (*index, spec)))
        .collect();
    let rows = rows.iter().map(|row| *row as usize).filter(|row| *row < table.len());
    let delimiter = match options.format {
        ExportFormat::Csv => ',',
        ExportFormat::Tsv => '\t',
        ExportFormat::Json => return export_json(table, rows, &columns, options.headers),
    };
    let titles =
        options.headers.then(|| columns.iter().map(|(_, spec)| spec.title.clone()).collect());
    let body = rows.map(|row| {
        columns
            .iter()
            .map(|(index, spec)| format_value(&table.get(row, *index), spec))
            .collect::<Vec<_>>()
    });
    write_delimited(titles.into_iter().chain(body), delimiter)
}

fn export_json(
    table: &Table,
    rows: impl Iterator<Item = usize>,
    columns: &[(usize, &ColumnSpec)],
    keyed: bool,
) -> String {
    let mut out = String::from("[");
    for (at, row) in rows.enumerate() {
        out.push_str(if at == 0 { "\n  " } else { ",\n  " });
        out.push(if keyed { '{' } else { '[' });
        for (place, (index, spec)) in columns.iter().enumerate() {
            if place > 0 {
                out.push_str(", ");
            }
            if keyed {
                json_string(&mut out, spec.id.as_str());
                out.push_str(": ");
            }
            json_value(&mut out, &table.get(row, *index), spec);
        }
        out.push(if keyed { '}' } else { ']' });
    }
    out.push_str(if out.len() > 1 { "\n]\n" } else { "]\n" });
    out
}
