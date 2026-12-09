// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_core::limits::MAX_FIND_MATCHES;
use grid_core::{
    Column, ColumnId, ColumnSpec, ColumnType, FindMatch, FindReply, FindRequest, FindStep, RowId,
    SourceError, Table, Value, fold,
};

use crate::ViewRow;
use crate::filter::text_matches;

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
    let mut found = Found::default();
    each_match(table, rows, columns, needle, |id, row, column_at| {
        if found.matches.len() == MAX_FIND_MATCHES {
            found.truncated = true;
            return false;
        }
        let column = columns[column_at].clone();
        found.matches.push(FindMatch { id, column, row, column_at });
        true
    })?;
    Ok(found)
}

/// Answers a [`FindRequest`] over the rows of its query's result: the
/// cell it moves to, where that lies among every match and how many
/// there are, counted in full however many there are. The cells
/// matched are those [`find`] matches.
pub fn find_step(
    table: &Table,
    rows: &[ViewRow],
    request: &FindRequest,
) -> Result<FindReply, SourceError> {
    let at = request.from;
    let (mut total, mut before, mut here) = (0, 0, false);
    let (mut first, mut last, mut after, mut prior) = (None, None, None, None);
    each_match(table, rows, &request.columns, &request.needle, |id, row, column_at| {
        let cell = || FindMatch { id, column: request.columns[column_at].clone(), row, column_at };
        total += 1;
        if first.is_none() {
            first = Some(cell());
        }
        last = Some((id, row, column_at));
        match at.map(|at| (row, column_at).cmp(&at)) {
            Some(std::cmp::Ordering::Less) => {
                before += 1;
                prior = Some((id, row, column_at));
            }
            Some(std::cmp::Ordering::Equal) => {
                here = true;
                if request.step == FindStep::Here {
                    after.get_or_insert_with(cell);
                }
            }
            _ if request.step != FindStep::Previous || at.is_none() => {
                after.get_or_insert_with(cell);
            }
            _ => {}
        }
        true
    })?;
    let cell = |(id, row, column_at): (RowId, usize, usize)| FindMatch {
        id,
        column: request.columns[column_at].clone(),
        row,
        column_at,
    };
    let (hit, ordinal) = match (request.step, at) {
        (FindStep::Previous, None) => (last.map(cell), total),
        (FindStep::Previous, Some(_)) => match prior {
            Some(prior) => (Some(cell(prior)), before),
            None => (last.map(cell), total),
        },
        (step, _) => match after {
            Some(after) => {
                let skipped = before + usize::from(here && step == FindStep::Next);
                (Some(after), skipped + 1)
            }
            None => (first, 1),
        },
    };
    let ordinal = hit.as_ref().map(|_| ordinal);
    Ok(FindReply { hit, ordinal, total: Some(total) })
}

/// Whether a cell's value holds a needle already folded (see
/// [`grid_core::fold`]), as [`find`] matches it: text, and a choice's
/// label, ignoring case and accents. An empty needle holds nothing.
pub fn value_holds(value: &Value, spec: &ColumnSpec, needle: &str) -> bool {
    let label = match value {
        Value::Text(text) => &**text,
        Value::Choice(choice) => match spec.choices.get(*choice as usize) {
            Some(label) => label.as_str(),
            None => return false,
        },
        _ => return false,
    };
    !needle.is_empty() && text_matches(label, needle, false)
}

/// Calls `found` with each matching cell, in reading order, until it
/// says to stop.
fn each_match(
    table: &Table,
    rows: &[ViewRow],
    columns: &[ColumnId],
    needle: &str,
    mut found: impl FnMut(RowId, usize, usize) -> bool,
) -> Result<(), SourceError> {
    let needle = fold(needle.trim());
    if needle.is_empty() {
        return Ok(());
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
                    values.get(row).and_then(|value| u32::try_from(*value).ok())
                }
                _ => None,
            };
            if !code.is_some_and(|code| matched.get(code as usize) == Some(&true)) {
                continue;
            }
            if !found(*id, at, column_at) {
                return Ok(());
            }
        }
    }
    Ok(())
}
