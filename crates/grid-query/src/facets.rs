// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_core::{Column, ColumnId, Filter, SourceError, Table, Value, compare};

use crate::exec::matched;

/// The most distinct values a facet lists. Past this a filter menu
/// offers search only.
pub const MAX_FACET_VALUES: usize = 10_000;

/// One distinct value of a column and how many rows hold it.
#[derive(Clone, Debug, PartialEq)]
pub struct FacetValue {
    pub value: Value,
    pub count: usize,
}

/// What a filter menu shows for one column: its distinct values with
/// counts, in the column's sort order, and the range they span.
#[derive(Clone, Debug, PartialEq, Default)]
pub struct Facet {
    /// Non-null values, not-a-number last. At most
    /// [`MAX_FACET_VALUES`].
    pub values: Vec<FacetValue>,
    /// Whether there were more distinct values than are listed.
    pub truncated: bool,
    /// Rows where the column is null.
    pub nulls: usize,
    /// The smallest and largest value, not-a-number aside.
    pub range: Option<(Value, Value)>,
}

/// The filter with the top-level conditions that read only `column`
/// taken out, so a column's menu counts what the other columns allow.
fn without_column(filter: &Filter, column: &ColumnId) -> Option<Filter> {
    let only_this = |part: &Filter| part.columns().iter().all(|id| *id == column);
    match filter {
        Filter::All(parts) => {
            let rest: Vec<Filter> = parts.iter().filter(|p| !only_this(p)).cloned().collect();
            (!rest.is_empty()).then_some(Filter::All(rest))
        }
        other if only_this(other) => None,
        other => Some(other.clone()),
    }
}

/// The distinct values of one column over the rows the query's other
/// filters and its search keep.
pub fn facet(
    table: &Table,
    query: &grid_core::ViewQuery,
    column: &ColumnId,
) -> Result<Facet, SourceError> {
    let index = table.column_index(column).ok_or(SourceError::UnknownColumn)?;
    let (spec, data) = table.column(index).ok_or(SourceError::UnknownColumn)?;
    let filter = query.filter.as_ref().and_then(|filter| without_column(filter, column));
    let rows = matched(table, filter.as_ref(), query)?.ones();
    let mut facet = Facet::default();
    let mut values: Vec<FacetValue> = Vec::new();
    if let Column::Text(text) = data {
        // Count codes, then order the distinct strings once.
        let mut counts = vec![0usize; text.dictionary().len()];
        let (codes, valid) = (text.codes(), text.validity());
        for row in &rows {
            let row = *row as usize;
            if valid[row] {
                counts[codes[row] as usize] += 1;
            } else {
                facet.nulls += 1;
            }
        }
        let ranks = text.ranks();
        let mut present: Vec<usize> = (0..counts.len()).filter(|code| counts[*code] > 0).collect();
        present.sort_unstable_by_key(|code| ranks[*code]);
        for code in present {
            let value = Value::Text(text.dictionary()[code].clone());
            values.push(FacetValue { value, count: counts[code] });
        }
    } else {
        let mut cells: Vec<Value> = Vec::with_capacity(rows.len());
        for row in &rows {
            match data.get(spec.ty, *row as usize) {
                Value::Null => facet.nulls += 1,
                cell => cells.push(cell),
            }
        }
        cells.sort_by(compare);
        for cell in cells {
            match values.last_mut() {
                Some(last) if compare(&last.value, &cell).is_eq() => last.count += 1,
                _ => values.push(FacetValue { value: cell, count: 1 }),
            }
        }
    }
    let ordinary: Vec<&FacetValue> = values.iter().filter(|v| v.value.class() == 0).collect();
    if let (Some(first), Some(last)) = (ordinary.first(), ordinary.last()) {
        facet.range = Some((first.value.clone(), last.value.clone()));
    }
    facet.truncated = values.len() > MAX_FACET_VALUES;
    values.truncate(MAX_FACET_VALUES);
    facet.values = values;
    Ok(facet)
}
