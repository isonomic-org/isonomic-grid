// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::{HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::{Column, ColumnId, ColumnSpec, SourceError, Value};

/// A row's identity. Stable for the life of the table and never
/// reused, so selection, edits and expansion survive sorting.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct RowId(pub u64);

/// Bounds on an in-memory table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Limits {
    /// The most rows; ten million by default.
    pub rows: usize,
    /// The most columns; 2,000 by default. [`Table::try_with_limits`]
    /// and import refuse a schema past it; [`Table::with_limits`] keeps
    /// the first so many columns.
    pub columns: usize,
    /// The largest text, JSON or bytes value, in bytes; 1 MiB by
    /// default.
    pub cell_bytes: usize,
}

impl Default for Limits {
    fn default() -> Self {
        Self { rows: 10_000_000, columns: 2_000, cell_bytes: 1 << 20 }
    }
}

/// A columnar table in memory: one typed vector per column, with a
/// row-ID vector beside them.
///
/// ```
/// use grid_core::{ColumnSpec, ColumnType, Table, Value};
///
/// let mut table = Table::new(vec![
///     ColumnSpec::new("name", "Name", ColumnType::Text),
///     ColumnSpec::new("score", "Score", ColumnType::Int),
/// ]);
/// let ada = table.push(&[Value::text("Ada"), Value::Int(9)])?;
/// let bo = table.push(&[Value::text("Bo"), Value::Int(4)])?;
///
/// // A removed row's ID is never given to another row.
/// table.remove(ada)?;
/// let cy = table.push(&[Value::text("Cy"), Value::Int(7)])?;
/// assert_ne!(cy, ada);
/// assert_eq!(table.row_of(bo), Some(0));
/// assert_eq!(table.row(1), vec![Value::text("Cy"), Value::Int(7)]);
/// # Ok::<(), grid_core::SourceError>(())
/// ```
#[derive(Clone, Debug)]
pub struct Table {
    pub(crate) specs: Vec<ColumnSpec>,
    pub(crate) columns: Vec<Column>,
    pub(crate) ids: Vec<RowId>,
    /// Positions by row ID, kept only while `ids` is out of ID order
    /// (a row put back or moved); in ID order, a row is found by binary
    /// search and a removal renumbers nothing.
    pub(crate) index: HashMap<RowId, usize>,
    /// Whether `ids` runs in ascending ID order, so `index` is empty.
    pub(crate) ascending: bool,
    pub(crate) next_id: u64,
    pub(crate) limits: Limits,
    pub(crate) version: u64,
    pub(crate) comparators: crate::Comparators,
    pub(crate) functions: crate::Functions,
    pub(crate) derive_errors: crate::derived::DeriveErrors,
}

/// Renames every column whose ID an earlier column already has.
fn unique_ids(specs: &mut [ColumnSpec]) {
    let mut taken: HashSet<ColumnId> = HashSet::with_capacity(specs.len());
    let mut repeated = Vec::new();
    for (index, spec) in specs.iter().enumerate() {
        if !taken.insert(spec.id.clone()) {
            repeated.push(index);
        }
    }
    // Names given later must miss every ID as declared, not only the
    // ones seen before them.
    for index in repeated {
        let base = specs[index].id.as_str().to_owned();
        let id = (2u64..)
            .map(|n| ColumnId::new(&format!("{base} {n}")))
            .find(|id| !taken.contains(id))
            .unwrap_or_else(|| specs[index].id.clone());
        taken.insert(id.clone());
        specs[index].id = id;
    }
}

impl Table {
    /// An empty table with the default [`Limits`]; columns past the
    /// column limit are dropped ([`Table::try_new`] refuses them).
    pub fn new(specs: Vec<ColumnSpec>) -> Self {
        Self::with_limits(specs, Limits::default())
    }

    /// An empty table with the default [`Limits`], or
    /// `SourceError::Limit("columns")` when there are more columns
    /// than the limit.
    pub fn try_new(specs: Vec<ColumnSpec>) -> Result<Self, SourceError> {
        Self::try_with_limits(specs, Limits::default())
    }

    /// An empty table with the given limits, or
    /// `SourceError::Limit("columns")` when there are more columns
    /// than `limits.columns`. Column IDs are made unique as
    /// [`Table::with_limits`] makes them.
    pub fn try_with_limits(specs: Vec<ColumnSpec>, limits: Limits) -> Result<Self, SourceError> {
        if specs.len() > limits.columns {
            return Err(SourceError::Limit("columns"));
        }
        Ok(Self::with_limits(specs, limits))
    }

    /// An empty table with the given limits. Column IDs are made
    /// unique: a repeated ID gets the first free suffix of ` 2`, ` 3`
    /// and so on, so every column can be named. Columns past
    /// `limits.columns` are dropped; [`Table::try_with_limits`]
    /// refuses them instead.
    pub fn with_limits(mut specs: Vec<ColumnSpec>, limits: Limits) -> Self {
        specs.truncate(limits.columns);
        unique_ids(&mut specs);
        let columns = specs.iter().map(|spec| Column::new(spec.ty)).collect();
        Self {
            specs,
            columns,
            ids: Vec::new(),
            index: HashMap::new(),
            ascending: true,
            next_id: 1,
            limits,
            version: 0,
            comparators: crate::Comparators::default(),
            functions: crate::Functions::new(),
            derive_errors: Default::default(),
        }
    }

    /// The comparators the table's columns may sort by.
    pub fn comparators(&self) -> &crate::Comparators {
        &self.comparators
    }

    /// Registers `comparator` under `name` for the table's columns to
    /// sort by, replacing one of the same name.
    pub fn register_comparator(&mut self, name: &str, comparator: crate::Comparator) {
        self.comparators.register(name, comparator);
    }

    /// Registers `comparator` under `name`, refusing a name already
    /// taken ([`crate::Comparators::try_register`]): the first stays.
    pub fn try_register_comparator(
        &mut self,
        name: &str,
        comparator: crate::Comparator,
    ) -> Result<(), SourceError> {
        self.comparators.try_register(name, comparator)
    }

    /// Whether rows can be sorted by the column `id`: it is there and
    /// sortable, the column it sorts by is there, and the comparator
    /// and derivation that column names are registered.
    pub fn can_sort_by(&self, id: &ColumnId) -> bool {
        let find = |id: &ColumnId| self.specs.iter().find(|spec| spec.id == *id);
        let Some(spec) = find(id).filter(|spec| spec.sortable) else { return false };
        let read = match &spec.sort_by {
            Some(other) => find(other),
            None => Some(spec),
        };
        read.is_some_and(|read| {
            read.comparator.as_deref().is_none_or(|name| self.comparators.get(name).is_some())
                && (read.derived.as_ref())
                    .is_none_or(|derived| self.functions.derived(&derived.function).is_some())
        })
    }

    /// The filters and aggregations the table's queries may name: the
    /// built-ins and those registered.
    pub fn functions(&self) -> &crate::Functions {
        &self.functions
    }

    /// Registers a filter under `name` for queries to name; a name
    /// already taken is refused ([`crate::Functions::register_filter`]).
    pub fn register_filter(
        &mut self,
        name: &str,
        entry: crate::FilterEntry,
    ) -> Result<(), SourceError> {
        self.functions.register_filter(name, entry)
    }

    /// Registers an aggregation under `name` for queries to name; a
    /// name already taken is refused.
    pub fn register_aggregation(
        &mut self,
        name: &str,
        entry: crate::AggregationEntry,
    ) -> Result<(), SourceError> {
        self.functions.register_aggregation(name, entry)
    }

    /// Replaces the table's filters and aggregations.
    pub fn set_functions(&mut self, functions: crate::Functions) {
        self.functions = functions;
    }

    /// Replaces the table's comparators.
    pub fn set_comparators(&mut self, comparators: crate::Comparators) {
        self.comparators = comparators;
    }

    /// The columns' declarations, in order.
    pub fn specs(&self) -> &[ColumnSpec] {
        &self.specs
    }

    /// Gives a column a new title, trimmed, and returns the old one.
    /// An empty title or one longer than
    /// [`crate::limits::MAX_TITLE_CHARS`] is refused, as is a column
    /// the table does not have.
    pub fn rename_column(&mut self, id: &ColumnId, title: &str) -> Result<String, SourceError> {
        let title = title.trim();
        if title.is_empty() {
            return Err(SourceError::Refused("a column's title cannot be empty"));
        }
        if title.chars().nth(crate::limits::MAX_TITLE_CHARS).is_some() {
            return Err(SourceError::Limit("a column's title is too long"));
        }
        let index = self.column_index(id).ok_or(SourceError::UnknownColumn)?;
        let old = std::mem::replace(&mut self.specs[index].title, title.to_owned());
        self.version += 1;
        Ok(old)
    }

    /// The number of rows.
    pub fn len(&self) -> usize {
        self.ids.len()
    }

    /// Whether there are no rows.
    pub fn is_empty(&self) -> bool {
        self.ids.is_empty()
    }

    /// Grows with every change; a cached result is valid while this
    /// stays the same.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// The position of a column, by ID.
    pub fn column_index(&self, id: &ColumnId) -> Option<usize> {
        self.specs.iter().position(|spec| spec.id == *id)
    }

    /// A column's declaration and cells, by position.
    pub fn column(&self, index: usize) -> Option<(&ColumnSpec, &Column)> {
        Some((self.specs.get(index)?, self.columns.get(index)?))
    }

    /// The ID of the row at a position in the table's own order.
    pub fn row_id(&self, row: usize) -> Option<RowId> {
        self.ids.get(row).copied()
    }

    /// Every row's ID, in the table's own order.
    pub fn row_ids(&self) -> &[RowId] {
        &self.ids
    }

    /// The position of a row, by ID.
    pub fn row_of(&self, id: RowId) -> Option<usize> {
        if self.ascending { self.ids.binary_search(&id).ok() } else { self.index.get(&id).copied() }
    }

    /// A cell, by positions; null when either is out of range.
    pub fn get(&self, row: usize, column: usize) -> Value {
        match self.column(column) {
            Some((spec, data)) if row < self.len() => data.get(spec.ty, row),
            _ => Value::Null,
        }
    }

    /// A row's values, by position, one per column.
    pub fn row(&self, row: usize) -> Vec<Value> {
        (0..self.specs.len()).map(|column| self.get(row, column)).collect()
    }

    pub(crate) fn check(&self, column: usize, value: &Value) -> Result<(), SourceError> {
        let spec = self.specs.get(column).ok_or(SourceError::UnknownColumn)?;
        if !spec.ty.accepts(value) {
            return Err(SourceError::WrongType(spec.id.clone()));
        }
        let bytes = match value {
            Value::Bytes(bytes) => bytes.len(),
            Value::Choices(choices) => choices.len().saturating_mul(4),
            other => other.as_str().map_or(0, str::len),
        };
        if bytes > self.limits.cell_bytes { Err(SourceError::Limit("cell size")) } else { Ok(()) }
    }

    /// Appends a row. Missing trailing values are null.
    pub fn push(&mut self, values: &[Value]) -> Result<RowId, SourceError> {
        self.check_row(values)?;
        let id = take_id(&mut self.next_id)?;
        self.append(id, values);
        Ok(id)
    }

    fn check_row(&self, values: &[Value]) -> Result<(), SourceError> {
        if self.len() >= self.limits.rows {
            return Err(SourceError::Limit("rows"));
        }
        if values.len() > self.specs.len() {
            return Err(SourceError::UnknownColumn);
        }
        for (column, value) in values.iter().enumerate() {
            self.check(column, value)?;
        }
        Ok(())
    }

    fn append(&mut self, id: RowId, values: &[Value]) {
        let row = self.len();
        for (column, data) in self.columns.iter_mut().enumerate() {
            data.put(row, values.get(column).unwrap_or(&Value::Null));
        }
        let derives = self.specs.iter().any(|spec| spec.derived.is_some());
        if self.ascending && self.ids.last().is_some_and(|last| *last > id) {
            self.set_index(false);
        }
        self.ids.push(id);
        if !self.ascending {
            self.index.insert(id, row);
        }
        if derives {
            self.derive_row(row);
        }
        self.version += 1;
    }

    /// Sets one cell and returns the value it replaced. A derived
    /// cell is set through its derivation's setter, when the column is
    /// editable and has one ([`Table::derived_inputs`]): its inputs
    /// take what the setter gives, all or none, and it is derived again.
    pub fn set(&mut self, id: RowId, column: usize, value: &Value) -> Result<Value, SourceError> {
        let row = self.row_of(id).ok_or(SourceError::UnknownRow(id))?;
        self.check(column, value)?;
        if self.specs[column].derived.is_some() {
            let old = self.get(row, column);
            for (at, _, new) in self.derived_inputs(id, column, value)? {
                self.set(id, at, &new)?;
            }
            return Ok(old);
        }
        let old = self.get(row, column);
        self.columns[column].put(row, value);
        self.derive_after(row, column);
        self.version += 1;
        Ok(old)
    }

    /// Removes a row and returns its values.
    pub fn remove(&mut self, id: RowId) -> Result<Vec<Value>, SourceError> {
        let row = self.row_of(id).ok_or(SourceError::UnknownRow(id))?;
        let values = self.row(row);
        for data in &mut self.columns {
            data.remove(row);
        }
        self.ids.remove(row);
        if !self.ascending {
            self.index.remove(&id);
            for (at, later) in self.ids.iter().enumerate().skip(row) {
                self.index.insert(*later, at);
            }
        }
        self.version += 1;
        Ok(values)
    }

    /// Keeps positions by ID in a map when `ids` is out of ID order,
    /// or none when it is in order.
    pub(crate) fn set_index(&mut self, ascending: bool) {
        self.ascending = ascending;
        self.index = if ascending {
            HashMap::new()
        } else {
            self.ids.iter().enumerate().map(|(at, id)| (*id, at)).collect()
        };
    }

    /// Puts back a removed row under its old ID, at the end. The largest
    /// ID is never handed out, so it is refused here.
    pub fn restore(&mut self, id: RowId, values: &[Value]) -> Result<(), SourceError> {
        check_restored(id)?;
        if self.row_of(id).is_some() {
            return Err(SourceError::Conflict);
        }
        self.check_row(values)?;
        self.append(id, values);
        // `id.0 < u64::MAX`, checked above.
        self.next_id = self.next_id.max(id.0 + 1);
        Ok(())
    }
}

/// Hands out the next row ID. IDs run from 1 to `u64::MAX - 1`; when they
/// run out, inserts are refused rather than an ID used twice.
pub(crate) fn take_id(next: &mut u64) -> Result<RowId, SourceError> {
    if *next == u64::MAX {
        return Err(SourceError::Limit("row IDs"));
    }
    let id = RowId(*next);
    *next += 1;
    Ok(id)
}

/// Refuses a restored ID that no insert can have handed out.
pub(crate) fn check_restored(id: RowId) -> Result<(), SourceError> {
    if id.0 == u64::MAX { Err(SourceError::Limit("row IDs")) } else { Ok(()) }
}
