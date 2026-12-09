// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A pivot laid out as a read-only table, to show in a grid: the keys
//! of the fields down the side in their own columns, then one column
//! per column the pivot makes, titled by its keys and figure, and a
//! last row of totals.

use grid_core::{
    AggregateFn, ColumnSpec, ColumnType, Format, PivotSpec, SourceError, Table, Value, ViewQuery,
};
use grid_formats::display_value;
use grid_query::{PivotResult, pivot};

/// A pivot as a table, with what each of its rows and columns is.
#[derive(Debug)]
pub struct PivotTable {
    /// The table to show: read-only.
    pub table: Table,
    /// The pivot it lays out.
    pub result: PivotResult,
    query: ViewQuery,
    /// Each table row's pivot row; `None` for the row of totals.
    rows: Vec<Option<usize>>,
    /// How many leading columns hold keys down the side.
    keys: usize,
}

impl PivotTable {
    /// Lays out a query's pivot over a table. Refused as
    /// [`grid_query::pivot`] refuses.
    pub fn new(source: &Table, query: &ViewQuery) -> Result<Self, SourceError> {
        let result = pivot(source, query)?;
        Self::from_result(source.specs(), query, result)
    }

    /// Lays out a pivot a source gave, over the source's columns.
    pub fn from_result(
        schema: &[ColumnSpec],
        query: &ViewQuery,
        result: PivotResult,
    ) -> Result<Self, SourceError> {
        let spec = query.pivot.as_ref().ok_or(SourceError::Refused("the query has no pivot"))?;
        // A source's answer is checked before it is laid out: one of
        // another shape than the spec asks is refused, never indexed.
        let width = result.columns.len();
        let fits = result.columns.iter().all(|column| {
            column.value < spec.values.len() && column.path.len() <= spec.columns.len()
        }) && result
            .rows
            .iter()
            .all(|row| row.cells.len() == width && row.path.len() <= spec.rows.len())
            && (result.totals.is_empty() || result.totals.len() == width);
        if !fits {
            return Err(SourceError::Failed("a pivot of another shape than asked".to_owned()));
        }
        let field_spec =
            |id: &grid_core::ColumnId| schema.iter().find(|spec| spec.id == *id).cloned();
        let mut specs = Vec::new();
        for (at, field) in spec.rows.iter().enumerate() {
            let from = field_spec(&field.column).ok_or(SourceError::UnknownColumn)?;
            let id = format!("pivot-row:{at}");
            specs.push(ColumnSpec { id: grid_core::ColumnId::new(&id), ..from }.read_only(true));
        }
        let keys = specs.len();
        let mut cells_by_column: Vec<Vec<Value>> = vec![Vec::new(); result.columns.len()];
        for row in &result.rows {
            for (at, cell) in row.cells.iter().enumerate() {
                cells_by_column[at].push(cell.clone());
            }
        }
        for (at, cell) in result.totals.iter().enumerate() {
            cells_by_column[at].push(cell.clone());
        }
        for (column, cells) in result.columns.iter().zip(&cells_by_column) {
            let aggregate = &spec.values[column.value];
            let from = field_spec(&aggregate.column).ok_or(SourceError::UnknownColumn)?;
            let mut title: Vec<String> = column
                .path
                .iter()
                .zip(&spec.columns)
                .map(|(key, field)| key_text(key, field_spec(&field.column).as_ref()))
                .collect();
            if column.path.len() < spec.columns.len() {
                title.push("Total".to_owned());
            }
            if spec.values.len() > 1 || title.is_empty() {
                title.push(format!("{} of {}", figure_name(aggregate.function), from.title));
            }
            let (ty, format) = figure_type(aggregate.function, &from, cells);
            let id = column.id();
            let mut made = ColumnSpec::new(id.as_str(), &title.join(" · "), ty).format(format);
            if ty == from.ty {
                // A smallest or largest choice shows its label.
                made.choices = from.choices.clone();
            }
            specs.push(made.read_only(true));
        }
        let mut table = Table::try_new(specs)?;
        let mut rows = Vec::with_capacity(result.rows.len() + 1);
        for (at, row) in result.rows.iter().enumerate() {
            let mut values: Vec<Value> = (0..keys).map(|level| key_at(row, level)).collect();
            values.extend(row.cells.iter().cloned());
            push(&mut table, values)?;
            rows.push(Some(at));
        }
        if !result.totals.is_empty() {
            let mut values = vec![Value::Null; keys];
            if let Some(first) = values.first_mut() {
                *first = total_key(table.specs().first());
            }
            values.extend(result.totals.iter().cloned());
            push(&mut table, values)?;
            rows.push(None);
        }
        Ok(Self { table, result, query: query.clone(), rows, keys })
    }

    /// The flat query whose rows make the cell at a table row and
    /// column: `None` on a column of keys.
    pub fn drill_through(&self, row: usize, column: usize) -> Option<ViewQuery> {
        let made = self.result.columns.get(column.checked_sub(self.keys)?)?;
        let path = match self.rows.get(row)? {
            Some(at) => self.result.rows.get(*at)?.path.clone(),
            None => Vec::new(),
        };
        self.query.drill_through(&path, &made.path)
    }

    /// The pivot's spec.
    pub fn spec(&self) -> Option<&PivotSpec> {
        self.query.pivot.as_ref()
    }
}

/// A row's key at a level: its own and its parents', none below it.
fn key_at(row: &grid_query::PivotRow, level: usize) -> Value {
    row.path.get(level).cloned().unwrap_or(Value::Null)
}

/// What the row of totals says in its first column of keys.
fn total_key(spec: Option<&ColumnSpec>) -> Value {
    match spec.map(|spec| spec.ty) {
        Some(ColumnType::Text) => Value::text("Total"),
        _ => Value::Null,
    }
}

/// A row pushed whole: a value its column cannot hold is left empty,
/// never refused.
fn push(table: &mut Table, mut values: Vec<Value>) -> Result<(), SourceError> {
    for (value, spec) in values.iter_mut().zip(table.specs()) {
        if !spec.ty.accepts(value) {
            *value = Value::Null;
        }
    }
    table.push(&values).map(drop)
}

fn key_text(key: &Value, spec: Option<&ColumnSpec>) -> String {
    match (key, spec) {
        (Value::Null, _) => "(empty)".to_owned(),
        (key, Some(spec)) => display_value(key, spec),
        (key, None) => format!("{key:?}"),
    }
}

/// The type and format of a figure's column: counts are plain whole
/// numbers; the rest take the type of their figures and the format
/// of the column they read.
fn figure_type(function: AggregateFn, from: &ColumnSpec, cells: &[Value]) -> (ColumnType, Format) {
    let counted = matches!(
        function,
        AggregateFn::Count | AggregateFn::CountValues | AggregateFn::CountDistinct
    );
    if counted {
        return (ColumnType::Int, Format::Plain);
    }
    let types = [
        ColumnType::Int,
        ColumnType::Float,
        ColumnType::Decimal,
        ColumnType::Duration,
        ColumnType::Date,
        ColumnType::DateTime,
        from.ty,
    ];
    let holds = |ty: &ColumnType| cells.iter().all(|cell| ty.accepts(cell));
    let first = cells.iter().find(|cell| !cell.is_null());
    let ty = types
        .iter()
        .copied()
        .filter(|ty| first.is_none_or(|cell| ty.accepts(cell)))
        .find(holds)
        .unwrap_or(from.ty);
    // A figure keeps the column's format while both are of its kind:
    // an average of amounts shows as amounts do.
    let numeric =
        |ty: ColumnType| matches!(ty, ColumnType::Int | ColumnType::Float | ColumnType::Decimal);
    let format = if ty == from.ty || (numeric(ty) && numeric(from.ty)) {
        from.format.clone()
    } else {
        Format::Plain
    };
    (ty, format)
}

fn figure_name(function: AggregateFn) -> &'static str {
    match function {
        AggregateFn::Count => "Count",
        AggregateFn::CountValues => "Values",
        AggregateFn::CountDistinct => "Distinct",
        AggregateFn::Sum => "Sum",
        AggregateFn::Average => "Average",
        AggregateFn::Min => "Min",
        AggregateFn::Max => "Max",
    }
}
