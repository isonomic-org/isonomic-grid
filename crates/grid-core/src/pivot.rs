// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A pivot: the rows kept, summarised by the keys of some columns down
//! the side and of others across the top, one figure per cell.

use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::{Aggregate, ColumnId, Compare, Direction, Filter, Value, ViewQuery};

/// The most columns a pivot makes, totals included. Past it the pivot
/// is refused, not cut: a cut pivot's totals would not add up to what
/// it shows.
pub const MAX_PIVOT_COLUMNS: usize = 1_000;
/// The most cells a pivot holds: rows shown times columns.
pub const MAX_PIVOT_CELLS: usize = 4_000_000;
/// The most fields down the side, and the most across the top.
pub const MAX_PIVOT_FIELDS: usize = 8;

/// One column whose keys head a pivot's rows or columns, ordered by
/// the column's own sort rule in the direction given: nulls last and
/// not-a-number after numbers either way.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct PivotField {
    /// The column.
    pub column: ColumnId,
    /// Which way its keys go.
    pub direction: Direction,
}

impl PivotField {
    /// A field whose keys go up.
    pub fn new(column: &str) -> Self {
        Self { column: ColumnId::new(column), direction: Direction::Ascending }
    }
}

/// Which totals a pivot shows.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct PivotTotals {
    /// A last row of figures over every row kept.
    pub grand_row: bool,
    /// Columns of figures over every column key, after the rest.
    pub grand_column: bool,
    /// After each group of columns but the innermost, its figures.
    pub column_subtotals: bool,
}

impl Default for PivotTotals {
    fn default() -> Self {
        Self { grand_row: true, grand_column: true, column_subtotals: false }
    }
}

/// What a pivot shows: fields down the side, fields across the top,
/// and the figures in each cell. Filter and search are applied first.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct PivotSpec {
    /// The fields down the side, outermost first. With none, one row
    /// holds every row kept.
    pub rows: Vec<PivotField>,
    /// The fields across the top, outermost first. With none, one
    /// column for each figure.
    pub columns: Vec<PivotField>,
    /// The figures in each cell, at least one.
    pub values: Vec<Aggregate>,
    /// Which totals are shown.
    pub totals: PivotTotals,
    /// What the row groups under each parent are ordered by; `None`,
    /// their keys.
    pub row_order: Option<PivotOrder>,
}

/// A pivot's rows ordered by one of the columns it makes: the row
/// groups under each parent by their figure there, nulls last and
/// not-a-number after numbers either way, ties in key order. A column
/// the pivot does not make leaves the rows in key order.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct PivotOrder {
    /// The column whose figures order the rows.
    pub column: PivotColumn,
    /// Which way.
    pub direction: Direction,
}

impl PivotOrder {
    /// Rows ordered by `column`'s figures, `direction` first.
    pub fn new(column: PivotColumn, direction: Direction) -> Self {
        Self { column, direction }
    }
}

impl PivotSpec {
    /// Fields down the side, fields across the top and figures, with the
    /// usual totals and the rows in key order; set the rest with
    /// [`with_totals`](Self::with_totals) and
    /// [`with_row_order`](Self::with_row_order).
    pub fn new(rows: Vec<PivotField>, columns: Vec<PivotField>, values: Vec<Aggregate>) -> Self {
        Self { rows, columns, values, ..Self::default() }
    }

    /// The same spec with these totals.
    pub fn with_totals(self, totals: PivotTotals) -> Self {
        Self { totals, ..self }
    }

    /// The same spec with its rows ordered so.
    pub fn with_row_order(self, order: PivotOrder) -> Self {
        Self { row_order: Some(order), ..self }
    }

    /// Whether rows can be ordered by a column this spec makes, with
    /// the columns of the table it reads: not by the smallest or largest
    /// of text, bytes, documents or custom values, which would order
    /// rows by collating text. A column past the spec's figures can.
    pub fn can_order_by(&self, column: &PivotColumn, schema: &[crate::ColumnSpec]) -> bool {
        let Some(value) = self.values.get(column.value) else { return true };
        let picks = matches!(value.function, crate::AggregateFn::Min | crate::AggregateFn::Max);
        let ty = schema.iter().find(|spec| spec.id == value.column).map(|spec| spec.ty);
        let textual = matches!(
            ty,
            Some(crate::ColumnType::Text | crate::ColumnType::Bytes)
                | Some(crate::ColumnType::Json | crate::ColumnType::Custom)
        );
        !(picks && textual)
    }
}

/// A column a pivot makes: the keys across the top that head it, and
/// which of the figures it shows. A path shorter than the fields
/// across the top is a subtotal; an empty one, the grand total.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct PivotColumn {
    /// The keys, outermost first.
    pub path: Vec<Value>,
    /// Which of the spec's values.
    pub value: usize,
}

impl PivotColumn {
    /// The column of the figure `value` under the keys `path` across the
    /// top: a shorter path is a subtotal, an empty one the grand total.
    pub fn new(path: Vec<Value>, value: usize) -> Self {
        Self { path, value }
    }

    /// An ID for the column that stays the same while its keys do,
    /// for its width and for a saved view: the keys, each with its
    /// type, and the value.
    pub fn id(&self) -> ColumnId {
        let keys: Vec<String> = self.path.iter().map(|key| format!("{key:?}")).collect();
        ColumnId::new(&format!("pivot:{}#{}", keys.join("/"), self.value))
    }
}

impl ViewQuery {
    /// The flat query whose rows make one cell of this query's pivot:
    /// its filter and search, and a test for each key of the cell's
    /// row path (down the side) and column path (across the top).
    /// Shorter paths are subtotals and totals. `None` with no pivot or
    /// a path longer than the fields.
    pub fn drill_through(&self, rows: &[Value], columns: &[Value]) -> Option<ViewQuery> {
        let pivot = self.pivot.as_ref()?;
        if rows.len() > pivot.rows.len() || columns.len() > pivot.columns.len() {
            return None;
        }
        // Into the filter's own "all" when it is one, so the query is
        // no deeper than the filter.
        let mut parts: Vec<Filter> = match &self.filter {
            Some(Filter::All(parts)) => parts.clone(),
            other => other.iter().cloned().collect(),
        };
        let fields = pivot.rows.iter().zip(rows).chain(pivot.columns.iter().zip(columns));
        for (field, key) in fields {
            let column = field.column.clone();
            parts.push(match key {
                Value::Null => Filter::IsNull { column },
                key => Filter::Is { column, compare: Compare::Eq, value: key.clone() },
            });
        }
        let filter = match parts.len() {
            0 => None,
            _ => Some(Filter::All(parts)),
        };
        Some(ViewQuery { filter, pivot: None, expanded: Default::default(), ..self.clone() })
    }
}

/// One row of a pivot: a group of the keys down the side.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PivotRow {
    /// Nesting level; the outermost field is 0.
    pub depth: usize,
    /// The keys from the outermost field down to this row's.
    pub path: Vec<Value>,
    /// How many rows kept it holds.
    pub count: usize,
    /// Whether the rows of the next field follow; false at the last.
    pub open: bool,
    /// One figure per column, in the order of the columns.
    pub cells: Vec<Value>,
}

/// A run of columns that share a key at one level of the header.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct HeaderSpan {
    /// The key; `None` over a total's columns.
    pub key: Option<Value>,
    /// The columns, by place.
    pub columns: Range<usize>,
}

/// A pivot, laid out.
#[derive(Clone, Debug, PartialEq)]
pub struct PivotResult {
    /// The columns made, in order.
    pub columns: Vec<PivotColumn>,
    /// The rows, flattened by the query's expansion.
    pub rows: Vec<PivotRow>,
    /// The figures over every row kept, per column; empty when the
    /// spec shows no grand row.
    pub totals: Vec<Value>,
    /// How many rows the filter and search kept.
    pub matched: usize,
    fields: usize,
}

impl PivotRow {
    /// A row `depth` deep with the keys `path`, holding `count` rows
    /// kept, `open` when the next field's rows follow, and one figure
    /// per column.
    pub fn new(
        depth: usize,
        path: Vec<Value>,
        count: usize,
        open: bool,
        cells: Vec<Value>,
    ) -> Self {
        Self { depth, path, count, open, cells }
    }
}

impl PivotResult {
    /// A pivot laid out: its columns, rows, totals, the rows kept, and
    /// how many fields head its columns.
    pub fn new(
        columns: Vec<PivotColumn>,
        rows: Vec<PivotRow>,
        totals: Vec<Value>,
        matched: usize,
        fields: usize,
    ) -> Self {
        Self { columns, rows, totals, matched, fields }
    }

    /// How many levels the header has: one per field across the top.
    pub fn header_levels(&self) -> usize {
        self.fields
    }

    /// The runs of columns that share a key at a level of the header.
    pub fn header(&self, level: usize) -> Vec<HeaderSpan> {
        let mut spans: Vec<HeaderSpan> = Vec::new();
        for (at, column) in self.columns.iter().enumerate() {
            let key = (column.path.len() > level).then(|| column.path[level].clone());
            let prefix = &column.path[..column.path.len().min(level + 1)];
            let joins = spans.last().is_some_and(|last| {
                let before = &self.columns[last.columns.start].path;
                let theirs = &before[..before.len().min(level + 1)];
                Value::same_path(theirs, prefix) && last.key.is_some() == key.is_some()
            });
            match spans.last_mut() {
                Some(last) if joins => last.columns.end = at + 1,
                _ => spans.push(HeaderSpan { key, columns: at..at + 1 }),
            }
        }
        spans
    }
}
