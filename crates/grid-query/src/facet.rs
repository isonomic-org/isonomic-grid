// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_core::limits::MAX_FACET_VALUES;
use grid_core::{
    ColumnId, ColumnType, Direction, Facet, FacetRequest, SourceError, Table, Value, fold,
};

use crate::exec::kept;
use crate::keys::keys;

fn ranged(ty: ColumnType) -> bool {
    ty.is_numeric() || matches!(ty, ColumnType::Date | ColumnType::DateTime)
}

/// The facet of one column under a query, counted with the parts of
/// its filter that test only this column taken out
/// (`Filter::without`). A needle, when not empty,
/// keeps the text and choice values whose label contains it, ignoring
/// case and accents; values of other types are not narrowed by it.
pub fn facet(
    table: &Table,
    query: &grid_core::ViewQuery,
    column: &ColumnId,
    needle: &str,
) -> Result<Facet, SourceError> {
    let others = query.filter.as_ref().and_then(|filter| filter.without(column));
    facet_over(table, query, others.as_ref(), column, needle)
}

/// The facet of one column over the rows a given filter and the
/// query's search keep; the query's own filter is not used. A caller
/// that knows which condition came from the column's menu passes the
/// rest, so the menu counts what choosing in it would give.
pub fn facet_over(
    table: &Table,
    query: &grid_core::ViewQuery,
    others: Option<&grid_core::Filter>,
    column: &ColumnId,
    needle: &str,
) -> Result<Facet, SourceError> {
    facet_within(table, query, others, column, needle, MAX_FACET_VALUES)
}

/// Answers a [`FacetRequest`]: the facet of its column over the rows
/// its query's filter and search keep, with at most its limit of
/// values.
pub fn facet_for(table: &Table, request: &FacetRequest) -> Result<Facet, SourceError> {
    let FacetRequest { query, column, needle, limit, .. } = request;
    let limit = (*limit).min(MAX_FACET_VALUES);
    facet_within(table, query, query.filter.as_ref(), column, needle, limit)
}

fn facet_within(
    table: &Table,
    query: &grid_core::ViewQuery,
    others: Option<&grid_core::Filter>,
    column: &ColumnId,
    needle: &str,
    limit: usize,
) -> Result<Facet, SourceError> {
    let index = table.column_index(column).ok_or(SourceError::UnknownColumn)?;
    let (spec, data) = table.column(index).ok_or(SourceError::UnknownColumn)?;
    let rows = kept(table, others, query)?.ones();
    let row_keys = keys(table, index, &rows, Direction::Ascending);
    let mut order: Vec<u32> = (0..rows.len() as u32).collect();
    crate::radix::sort_by(&mut order, &row_keys);
    let needle = fold(needle.trim());
    let label = |value: &Value| -> Option<String> {
        match value {
            Value::Text(text) => Some(fold(text)),
            Value::Choice(choice) => spec.choices.get(*choice as usize).map(|label| fold(label)),
            _ => None,
        }
    };
    let mut facet = Facet {
        values: Vec::new(),
        nulls: 0,
        distinct: 0,
        truncated: false,
        rows: rows.len(),
        min: Value::Null,
        max: Value::Null,
    };
    let mut start = 0;
    while start < order.len() {
        let key = row_keys[order[start] as usize];
        let mut end = start + 1;
        while end < order.len() && row_keys[order[end] as usize] == key {
            end += 1;
        }
        let count = end - start;
        let row = rows[order[start] as usize] as usize;
        start = end;
        if key.0 == 2 {
            facet.nulls += count;
            continue;
        }
        facet.distinct += 1;
        let value = data.get(spec.ty, row);
        if ranged(spec.ty) && value.class() == 0 {
            if facet.min.is_null() {
                facet.min = value.clone();
            }
            facet.max = value.clone();
        }
        if !needle.is_empty() && label(&value).is_some_and(|label| !label.contains(&needle)) {
            continue;
        }
        if facet.values.len() >= limit {
            facet.truncated = true;
            continue;
        }
        facet.values.push((value, count));
    }
    Ok(facet)
}
