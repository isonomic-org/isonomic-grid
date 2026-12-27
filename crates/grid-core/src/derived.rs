// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Columns whose values a registered function derives from other
//! columns of the same row.

use serde::{Deserialize, Serialize};

use crate::{ColumnId, ColumnType, RowId, Table, Value};

/// A registered derivation: the value of a derived cell from the
/// values of its inputs in the same row, in the order the column
/// declares them. It must be pure and deterministic.
pub type DeriveFn = fn(&[Value]) -> Value;

/// A derivation's setter: from a value given to a derived cell and
/// the current values of its inputs, in the order the column declares
/// them, the inputs' new values, one for each; `None` refuses the
/// value. It must be pure and deterministic.
pub type DeriveSetFn = fn(&Value, &[Value]) -> Option<Vec<Value>>;

/// A derivation registered by name.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct DerivedEntry {
    /// What a menu calls it.
    pub label: String,
    /// The type of value it gives; a value of another type is an error.
    pub result: ColumnType,
    pub(crate) run: DeriveFn,
    pub(crate) set: Option<DeriveSetFn>,
}

impl DerivedEntry {
    /// A derivation giving values of type `result`.
    pub fn new(label: &str, result: ColumnType, run: DeriveFn) -> Self {
        Self { label: label.to_owned(), result, run, set: None }
    }

    /// The same derivation with a setter, so that a derived column
    /// made editable ([`crate::ColumnSpec::read_only`] with `false`)
    /// takes edits: a value set on a derived cell sets its inputs to
    /// what the setter gives, and the cell is derived from them again.
    ///
    /// ```
    /// use grid_core::*;
    ///
    /// fn full(inputs: &[Value]) -> Value {
    ///     match (&inputs[0], &inputs[1]) {
    ///         (Value::Text(first), Value::Text(last)) => Value::text(&format!("{first} {last}")),
    ///         _ => Value::Null,
    ///     }
    /// }
    /// fn split(value: &Value, _: &[Value]) -> Option<Vec<Value>> {
    ///     let Value::Text(text) = value else { return None };
    ///     let (first, last) = text.split_once(' ')?;
    ///     Some(vec![Value::text(first), Value::text(last)])
    /// }
    /// let mut table = Table::new(vec![
    ///     ColumnSpec::new("first", "First", ColumnType::Text),
    ///     ColumnSpec::new("last", "Last", ColumnType::Text),
    ///     ColumnSpec::new("full", "Name", ColumnType::Text)
    ///         .derived("full", &["first", "last"])
    ///         .read_only(false),
    /// ]);
    /// let entry = DerivedEntry::new("Full name", ColumnType::Text, full).with_setter(split);
    /// table.register_derived("full", entry)?;
    /// let ada = table.push(&[Value::text("Ada"), Value::text("Byron")])?;
    /// table.set(ada, 2, &Value::text("Ada Lovelace"))?;
    /// assert_eq!(table.get(0, 1), Value::text("Lovelace"));
    /// assert_eq!(table.get(0, 2), Value::text("Ada Lovelace"));
    /// # Ok::<(), SourceError>(())
    /// ```
    pub fn with_setter(mut self, set: DeriveSetFn) -> Self {
        self.set = Some(set);
        self
    }

    /// The function.
    pub fn run(&self) -> DeriveFn {
        self.run
    }

    /// The setter, if it has one.
    pub fn setter(&self) -> Option<DeriveSetFn> {
        self.set
    }
}

/// A column's cells derived from other columns of the same row by a
/// registered function ([`crate::Table::register_derived`]).
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct Derived {
    /// The registered derivation's name.
    pub function: String,
    /// The columns it reads, in the order it is given them. An edit
    /// to one of them derives that row's cell again; no other edit
    /// does.
    pub inputs: Vec<ColumnId>,
}

impl Derived {
    /// The derivation `function` over these input columns.
    pub fn new(function: &str, inputs: &[&str]) -> Self {
        Self {
            function: function.to_owned(),
            inputs: inputs.iter().map(|id| ColumnId::new(id)).collect(),
        }
    }
}

impl Table {
    /// Registers a derivation under `name` and derives every cell of
    /// the columns that name it. A name already taken, by any function,
    /// is refused.
    pub fn register_derived(
        &mut self,
        name: &str,
        entry: DerivedEntry,
    ) -> Result<(), crate::SourceError> {
        self.functions.register_derived(name, entry)?;
        let columns: Vec<usize> = (self.specs.iter().enumerate())
            .filter(|(_, spec)| spec.derived.as_ref().is_some_and(|d| d.function == name))
            .map(|(at, _)| at)
            .collect();
        for row in 0..self.len() {
            for column in &columns {
                self.derive_cell(row, *column);
            }
        }
        self.version += 1;
        Ok(())
    }

    /// Whether the cell at `row` (a position) of a derived column could
    /// not be derived: its derivation is not registered, failed, or
    /// gave a value not of the column's type. Such a cell is null.
    pub fn derive_failed(&self, row: usize, column: usize) -> bool {
        match (self.row_id(row), self.specs.get(column)) {
            (Some(id), Some(spec)) => self.derive_errors.contains(&(id, spec.id.clone())),
            _ => false,
        }
    }

    /// Whether the column at `column` is derived and its derivation is
    /// registered.
    pub fn derivation_known(&self, column: usize) -> bool {
        match self.specs.get(column).and_then(|spec| spec.derived.as_ref()) {
            Some(derived) => self.functions.derived(&derived.function).is_some(),
            None => true,
        }
    }

    /// What setting a derived cell sets: each input's place, the value
    /// it holds and the value the derivation's setter gives it, for the
    /// inputs it changes. Refused, changing nothing, when the column is
    /// read-only, has no registered setter, the setter refuses or
    /// panics, gives a count of values other than the inputs', or a
    /// value an input does not take.
    pub fn derived_inputs(
        &self,
        id: RowId,
        column: usize,
        value: &Value,
    ) -> Result<Vec<(usize, Value, Value)>, crate::SourceError> {
        use crate::SourceError::Refused;
        let row = self.row_of(id).ok_or(crate::SourceError::UnknownRow(id))?;
        let spec = self.specs.get(column).ok_or(crate::SourceError::UnknownColumn)?;
        let derived = spec.derived.as_ref().ok_or(Refused("the column is not derived"))?;
        let entry = self.functions.derived(&derived.function);
        let set = match entry.and_then(DerivedEntry::setter) {
            Some(set) if spec.editable => set,
            _ => return Err(Refused("a derived column's cells are derived")),
        };
        self.check(column, value)?;
        let places = (derived.inputs.iter())
            .map(|input| self.column_index(input).ok_or(crate::SourceError::UnknownColumn))
            .collect::<Result<Vec<usize>, _>>()?;
        let olds: Vec<Value> = places.iter().map(|at| self.get(row, *at)).collect();
        let news = std::panic::catch_unwind(|| set(value, &olds))
            .ok()
            .flatten()
            .filter(|news| news.len() == olds.len())
            .ok_or(Refused("the derivation's setter refused the value"))?;
        let mut sets = Vec::new();
        for ((at, old), new) in places.into_iter().zip(olds).zip(news) {
            if self.specs[at].derived.is_some() {
                return Err(Refused("a derived column's inputs are derived"));
            }
            self.check(at, &new)?;
            if old != new {
                sets.push((at, old, new));
            }
        }
        Ok(sets)
    }

    /// Derives every derived cell of every row, after the columns
    /// changed: one added, retyped or deleted.
    pub(crate) fn derive_all(&mut self) {
        if self.specs.iter().any(|spec| spec.derived.is_some()) {
            for row in 0..self.len() {
                self.derive_row(row);
            }
        }
    }

    /// Derives every derived cell of the row at `row`, in column order.
    pub(crate) fn derive_row(&mut self, row: usize) {
        for column in 0..self.specs.len() {
            if self.specs[column].derived.is_some() {
                self.derive_cell(row, column);
            }
        }
    }

    /// Derives the row's cells that read `input`.
    pub(crate) fn derive_after(&mut self, row: usize, input: usize) {
        let Some(id) = self.specs.get(input).map(|spec| spec.id.clone()) else { return };
        for column in 0..self.specs.len() {
            let reads = (self.specs[column].derived.as_ref())
                .is_some_and(|derived| derived.inputs.contains(&id));
            if reads {
                self.derive_cell(row, column);
            }
        }
    }

    fn derive_cell(&mut self, row: usize, column: usize) {
        let Some(id) = self.row_id(row) else { return };
        let Some(derived) = self.specs[column].derived.as_ref() else { return };
        let ty = self.specs[column].ty;
        let inputs: Vec<Value> = (derived.inputs.iter())
            .map(|input| self.column_index(input).map_or(Value::Null, |at| self.get(row, at)))
            .collect();
        let value = (self.functions.derived(&derived.function))
            .and_then(|entry| std::panic::catch_unwind(|| (entry.run)(&inputs)).ok())
            .filter(|value| ty.accepts(value) && self.check(column, value).is_ok());
        let failed = value.is_none();
        self.columns[column].put(row, value.as_ref().unwrap_or(&Value::Null));
        let key = (id, self.specs[column].id.clone());
        if failed {
            self.derive_errors.insert(key);
        } else {
            self.derive_errors.remove(&key);
        }
    }
}

/// A derived cell that could not be derived, by row ID and column ID.
pub(crate) type DeriveErrors = std::collections::BTreeSet<(RowId, ColumnId)>;
