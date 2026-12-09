// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_core::Table;
use grid_core::limits::MAX_EXPORT_ROWS;

use crate::{display_value, format_value, write_delimited};

/// How a view is written out as delimited text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ExportOptions {
    /// The field separator: `,` for a file, a tab for the clipboard.
    pub delimiter: char,
    /// Whether the first line holds the column titles.
    pub headers: bool,
    /// Cells as they are shown (`1,234.50`) instead of their plain
    /// form (`1234.5`), which reads back exactly.
    pub formatted: bool,
}

impl ExportOptions {
    /// A comma-separated file with a header line and plain values.
    pub fn file() -> Self {
        Self { delimiter: ',', headers: true, formatted: false }
    }
}

/// Exported text, and how much of the view it holds.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Export {
    /// The delimited text.
    pub text: String,
    /// Data rows written, the header line not counted.
    pub rows: usize,
    /// Whether rows were left out at the export limit.
    pub truncated: bool,
}

impl Export {
    /// Text of `rows` rows, `truncated` when rows were left out at the
    /// limit.
    pub fn new(text: String, rows: usize, truncated: bool) -> Self {
        Self { text, rows, truncated }
    }
}

/// Writes the given rows and columns of a table, in the order given,
/// as delimited text. Rows and columns the table does not have are
/// skipped; rows past the export limit are left out and reported.
pub fn export_delimited(
    table: &Table,
    rows: impl IntoIterator<Item = usize>,
    columns: &[usize],
    options: ExportOptions,
) -> Export {
    let columns: Vec<_> =
        columns.iter().filter_map(|index| Some((*index, table.column(*index)?.0))).collect();
    let mut rows = rows.into_iter().filter(|row| *row < table.len());
    let mut written = 0;
    let header =
        options.headers.then(|| columns.iter().map(|(_, spec)| spec.title.clone()).collect());
    let lines = header.into_iter().chain(rows.by_ref().take(MAX_EXPORT_ROWS).map(|row| {
        written += 1;
        columns
            .iter()
            .map(|(index, spec)| {
                let value = table.get(row, *index);
                if options.formatted {
                    display_value(&value, spec)
                } else {
                    format_value(&value, spec)
                }
            })
            .collect::<Vec<String>>()
    }));
    let text = write_delimited(lines, options.delimiter);
    Export { text, rows: written, truncated: rows.next().is_some() }
}
