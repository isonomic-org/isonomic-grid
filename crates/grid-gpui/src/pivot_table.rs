// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A pivot laid out as a read-only table, to show in a grid: the keys
//! of the fields down the side in their own columns, then one column
//! per column the pivot makes, titled by its keys and figure, and a
//! last row of totals.

use grid_core::{
    AggregateFn, ColumnId, ColumnSpec, ColumnType, Expansion, Format, PivotSpec, SourceError,
    Table, Value, ViewQuery,
};
use grid_formats::display_value;
use grid_query::{PivotResult, pivot};

use crate::header_groups::ColumnGroup;

/// The ID of the column [`PivotTable::grouped`] adds last, holding each
/// row's parent row: the row of the next field out that it is under.
pub const PIVOT_PARENT: &str = "pivot-parent";

/// The ID of the column [`PivotTable::grouped`] adds after
/// [`PIVOT_PARENT`], true on the row of totals alone, which a grid on
/// the pivot sorts by first so that row stays last.
pub const PIVOT_TOTALS: &str = "pivot-totals";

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
    /// The source's columns, for the keys' formats.
    source: Vec<ColumnSpec>,
}

impl PivotTable {
    /// Lays out a query's pivot over a table. Refused as
    /// [`grid_query::pivot`] refuses. Every row group is laid out, so
    /// a grid can open each; the query's expansion says which a grid
    /// of it shows open ([`GridState::from_pivot`](crate::GridState::from_pivot)).
    /// When every row group would pass [`grid_core::MAX_PIVOT_CELLS`],
    /// only those the expansion shows are laid out.
    pub fn new(source: &Table, query: &ViewQuery) -> Result<Self, SourceError> {
        let result = match pivot(source, &every_row(query)) {
            Err(SourceError::Limit("pivot cells")) if query.expanded != Expansion::All => {
                pivot(source, query)?
            }
            other => other?,
        };
        Self::from_result(source.specs(), query, result)
    }

    /// Lays out a pivot a source gave, over the source's columns. A
    /// row group the result has no rows under cannot be opened in a
    /// grid of it; [`every_row`] gives the query to ask with.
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
            && (result.totals.is_empty() || result.totals.len() == width)
            && result.header_levels() <= spec.columns.len();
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
                title.push(figure_title(aggregate.function, &from.title));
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
        Ok(Self { table, result, query: query.clone(), rows, keys, source: schema.to_vec() })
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

    /// The columns of the table the pivot reads.
    pub(crate) fn source_specs(&self) -> &[ColumnSpec] {
        &self.source
    }

    /// The query the pivot was laid out for; its expansion says which
    /// row groups a grid of it shows open.
    pub fn query(&self) -> &ViewQuery {
        &self.query
    }

    /// A table row's path of keys, outermost first: `None` for the
    /// row of totals or past the end.
    pub fn path(&self, row: usize) -> Option<&[Value]> {
        let at = (*self.rows.get(row)?)?;
        Some(&self.result.rows.get(at)?.path)
    }

    /// Each table row's parent: the nearest row above it one level
    /// out, `None` at the outermost level and for the row of totals.
    pub(crate) fn parents(&self) -> Vec<Option<usize>> {
        let mut last_at: Vec<usize> = Vec::new();
        let mut out = Vec::with_capacity(self.rows.len());
        for (row, at) in self.rows.iter().enumerate() {
            let Some(depth) = at.and_then(|at| self.result.rows.get(at)).map(|row| row.depth)
            else {
                out.push(None);
                continue;
            };
            last_at.truncate(depth);
            out.push(depth.checked_sub(1).and_then(|up| last_at.get(up).copied()));
            if last_at.len() == depth {
                last_at.push(row);
            }
        }
        out
    }

    /// The same table with its columns titled by their innermost key
    /// alone (or their figure, with several), and the levels of column
    /// groups that hold the outer keys, to draw above them. A last
    /// column, [`PIVOT_PARENT`], holds each row's parent, for a grid to
    /// show the rows as a tree whose groups open and close, and
    /// [`PIVOT_TOTALS`] after it marks the row of totals.
    pub fn grouped(&self) -> (Table, Vec<Vec<ColumnGroup>>) {
        let Some(spec) = self.spec() else { return (self.table.clone(), Vec::new()) };
        let values = spec.values.len();
        let levels = self.result.header_levels() + usize::from(values > 1);
        // Every level but the last goes above the titles; with several
        // figures, the last too, and the titles name the figures.
        let above = levels.saturating_sub(1);
        let ids: Vec<ColumnId> =
            self.table.specs().iter().skip(self.keys).map(|spec| spec.id.clone()).collect();
        let mut groups = Vec::with_capacity(above);
        for level in 0..above {
            let spans = self.result.header(level);
            let level_groups = spans.into_iter().map(|span| {
                let title = match &span.key {
                    Some(key) => {
                        let field = spec.columns.get(level).map(|field| &field.column);
                        let column = field.and_then(|id| self.source.iter().find(|s| s.id == *id));
                        key_text(key, column)
                    }
                    None => "Total".to_owned(),
                };
                let columns = ids.get(span.columns.clone()).map_or_else(Vec::new, <[_]>::to_vec);
                ColumnGroup::new(&title, columns)
            });
            groups.push(level_groups.collect());
        }
        let mut specs = self.table.specs().to_vec();
        for (at, column) in self.result.columns.iter().enumerate() {
            let Some(made) = specs.get_mut(self.keys + at) else { continue };
            made.title = match (values > 1, column.path.len()) {
                (true, _) => spec.values.get(column.value).map_or_else(String::new, |value| {
                    let from = self.source.iter().find(|s| s.id == value.column);
                    figure_title(value.function, from.map_or("", |s| &s.title))
                }),
                (false, length) if length == spec.columns.len() && length > 0 => {
                    let field = spec.columns.get(length - 1).map(|field| &field.column);
                    let from = field.and_then(|id| self.source.iter().find(|s| s.id == *id));
                    key_text(&column.path[length - 1], from)
                }
                // A subtotal or the grand total, under its span.
                (false, _) if !spec.columns.is_empty() => "Total".to_owned(),
                (false, _) => made.title.clone(),
            };
        }
        specs.push(ColumnSpec::new(PIVOT_PARENT, "Parent", ColumnType::Ref).read_only(true));
        specs.push(ColumnSpec::new(PIVOT_TOTALS, "Totals", ColumnType::Bool).read_only(true));
        let mut table = Table::new(specs);
        let mut ids = Vec::with_capacity(self.table.len());
        for (row, parent) in self.parents().into_iter().enumerate() {
            let mut values = self.table.row(row);
            let parent = parent.and_then(|up| ids.get(up).copied().flatten());
            values.push(parent.map_or(Value::Null, |id: grid_core::RowId| Value::Ref(id.0)));
            values.push(Value::Bool(self.rows.get(row).is_some_and(Option::is_none)));
            ids.push(table.push(&values).ok());
        }
        (table, groups)
    }
}

/// The query to ask a pivot with so that every row group is laid out:
/// `query` with every group open.
pub fn every_row(query: &ViewQuery) -> ViewQuery {
    ViewQuery { expanded: Expansion::All, ..query.clone() }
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

/// A figure's title: its function, of the column it reads.
fn figure_title(function: AggregateFn, column: &str) -> String {
    figure_name(function).map_or_else(|| column.to_owned(), |name| format!("{name} of {column}"))
}

/// `None` for a function this version does not know: it shows no figure. A named
/// one shows its name.
fn figure_name(function: AggregateFn) -> Option<&'static str> {
    Some(match function {
        AggregateFn::Count => "Count",
        AggregateFn::CountValues => "Values",
        AggregateFn::CountDistinct => "Distinct",
        AggregateFn::Sum => "Sum",
        AggregateFn::Average => "Average",
        AggregateFn::Min => "Min",
        AggregateFn::Max => "Max",
        AggregateFn::Named(name) => name.as_str(),
        _ => return None,
    })
}
