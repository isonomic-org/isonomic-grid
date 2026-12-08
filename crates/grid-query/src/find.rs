// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_core::limits::MAX_FIND_MATCHES;
use grid_core::{Column, ColumnId, ColumnType, RowId, SourceError, Table, fold};

use crate::ViewRow;
use crate::filter::text_matches;

/// One cell find matched: by row ID and column ID, which outlast the
/// view, and by its place in the view it was found in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindMatch {
    /// The row.
    pub id: RowId,
    /// The column.
    pub column: ColumnId,
    /// Position among the view's rows, group rows included.
    pub row: usize,
    /// Position among the searched columns.
    pub column_at: usize,
}

/// The cells that hold the text, in reading order: row by row, and
/// across the columns within a row.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    /// The cells, in reading order.
    pub matches: Vec<FindMatch>,
    /// Whether matches were left out past `MAX_FIND_MATCHES`.
    pub truncated: bool,
}

impl Found {
    /// The first match after a cell, wrapping past the last one to
    /// the first. With no cell, the first match.
    pub fn next(&self, after: Option<(usize, usize)>) -> Option<&FindMatch> {
        let Some(at) = after else { return self.matches.first() };
        let later = self.matches.partition_point(|m| (m.row, m.column_at) <= at);
        self.matches.get(later).or_else(|| self.matches.first())
    }

    /// The last match before a cell, wrapping past the first one to
    /// the last. With no cell, the last match.
    pub fn previous(&self, before: Option<(usize, usize)>) -> Option<&FindMatch> {
        let Some(at) = before else { return self.matches.last() };
        let earlier = self.matches.partition_point(|m| (m.row, m.column_at) < at);
        earlier.checked_sub(1).and_then(|i| self.matches.get(i)).or_else(|| self.matches.last())
    }

    /// Where a match lies among all of them, counting from one, for
    /// "3 of 12".
    pub fn ordinal(&self, id: RowId, column: &ColumnId) -> Option<usize> {
        let at = self.matches.iter().position(|m| m.id == id && m.column == *column)?;
        Some(at + 1)
    }
}

/// Finds the cells of the given rows and columns whose text contains
/// the needle, ignoring case and accents: the same cells a search for
/// it keeps rows by, text and choice labels. Group rows are passed
/// over. An empty needle finds nothing.
pub fn find(
    table: &Table,
    rows: &[ViewRow],
    columns: &[ColumnId],
    needle: &str,
) -> Result<Found, SourceError> {
    let needle = fold(needle.trim());
    let mut found = Found::default();
    if needle.is_empty() {
        return Ok(found);
    }
    // For each column, which of its distinct texts hold the needle.
    let mut hits: Vec<Option<(usize, Vec<bool>)>> = Vec::with_capacity(columns.len());
    for id in columns {
        let index = table.column_index(id).ok_or(SourceError::UnknownColumn)?;
        let (spec, data) = table.column(index).ok_or(SourceError::UnknownColumn)?;
        let matched: Option<Vec<bool>> = match data {
            Column::Text(text) => Some(
                text.dictionary().iter().map(|entry| text_matches(entry, &needle, false)).collect(),
            ),
            _ if spec.ty == ColumnType::Choice => {
                Some(spec.choices.iter().map(|label| text_matches(label, &needle, false)).collect())
            }
            _ => None,
        };
        hits.push(matched.map(|matched| (index, matched)));
    }
    for (at, view_row) in rows.iter().enumerate() {
        let ViewRow::Data { row, id, .. } = view_row else { continue };
        let row = *row as usize;
        for (column_at, hit) in hits.iter().enumerate() {
            let Some((index, matched)) = hit else { continue };
            let Some((_, data)) = table.column(*index) else { continue };
            let code = match data {
                Column::Text(text) if text.is_valid(row) => text.codes().get(row).copied(),
                Column::Int(values, valid) if valid.get(row) == Some(&true) => {
                    u32::try_from(values[row]).ok()
                }
                _ => None,
            };
            if !code.is_some_and(|code| matched.get(code as usize) == Some(&true)) {
                continue;
            }
            if found.matches.len() == MAX_FIND_MATCHES {
                found.truncated = true;
                return Ok(found);
            }
            found.matches.push(FindMatch {
                id: *id,
                column: columns[column_at].clone(),
                row: at,
                column_at,
            });
        }
    }
    Ok(found)
}
