// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rows an app keeps and changes itself, bound to a grid: every
//! change the app makes is noted as an edit, and the grid takes them
//! in, a frame's at once, without the app asking it to refresh. The
//! grid copies the values into its own store and holds only a weak
//! handle on the rows, so it never reads app memory that is gone:
//! when the app drops the rows, the grid keeps what it last had.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::{Rc, Weak};

use crate::{Change, ColumnId, ColumnSpec, Edit, RowId, Table, Value};

/// Rows an app owns and changes, which a grid bound to them follows
/// ([`Binding`]). Clones share the rows.
///
/// ```
/// use grid_core::*;
///
/// let rows = BoundRows::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
/// let binding = rows.binding();
/// let one = rows.push(vec![Value::Int(1)]);
/// assert!(rows.set(one, &ColumnId::new("n"), Value::Int(2)));
/// // The grid takes the changes as edits, in order.
/// let Some(BoundUpdate::Edits(edits)) = binding.take() else { panic!() };
/// assert_eq!(edits.len(), 2);
/// assert!(binding.take().is_none(), "each change once");
/// // When the app drops the rows, the grid hears so once.
/// drop(rows);
/// assert!(matches!(binding.take(), Some(BoundUpdate::Dropped)));
/// assert!(binding.take().is_none());
/// ```
#[derive(Clone)]
pub struct BoundRows {
    inner: Rc<RefCell<Inner>>,
}

struct Inner {
    schema: Vec<ColumnSpec>,
    rows: Vec<(RowId, Vec<Value>)>,
    index: HashMap<RowId, usize>,
    next: u64,
    pending: Vec<Edit>,
    /// The rows or the schema were replaced: the grid takes them whole.
    reset: bool,
    /// Changes asked for rows or columns the rows do not have.
    skipped: usize,
    /// Told when something waits to be taken, so a grid can draw again.
    wake: Option<Rc<dyn Fn()>>,
}

/// What a grid bound to [`BoundRows`] takes in.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub enum BoundUpdate {
    /// The app's changes since the last take, in order.
    Edits(Vec<Edit>),
    /// The rows were replaced, or the schema changed: every row, under
    /// its ID, with the columns as they now are.
    Reset(Box<Table>),
    /// The app dropped the rows: nothing more will come.
    Dropped,
}

/// A grid's handle on [`BoundRows`]: weak, so the rows go when the app
/// drops them.
#[derive(Clone)]
pub struct Binding {
    inner: Weak<RefCell<Inner>>,
    /// Whether the rows being gone was said.
    told: std::rc::Rc<std::cell::Cell<bool>>,
}

impl BoundRows {
    /// No rows, with these columns.
    pub fn new(schema: Vec<ColumnSpec>) -> Self {
        let inner = Inner {
            schema,
            rows: Vec::new(),
            index: HashMap::new(),
            next: 1,
            pending: Vec::new(),
            reset: false,
            skipped: 0,
            wake: None,
        };
        Self { inner: Rc::new(RefCell::new(inner)) }
    }

    /// A handle for a grid to follow the rows by.
    pub fn binding(&self) -> Binding {
        Binding { inner: Rc::downgrade(&self.inner), told: Default::default() }
    }

    /// The columns.
    pub fn schema(&self) -> Vec<ColumnSpec> {
        self.inner.borrow().schema.clone()
    }

    /// How many rows there are.
    pub fn len(&self) -> usize {
        self.inner.borrow().rows.len()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The rows' IDs, in order.
    pub fn ids(&self) -> Vec<RowId> {
        self.inner.borrow().rows.iter().map(|(id, _)| *id).collect()
    }

    /// A row's values, one per column.
    pub fn row(&self, id: RowId) -> Option<Vec<Value>> {
        let inner = self.inner.borrow();
        let at = *inner.index.get(&id)?;
        inner.rows.get(at).map(|(_, values)| values.clone())
    }

    /// A cell's value.
    pub fn get(&self, id: RowId, column: &ColumnId) -> Option<Value> {
        let inner = self.inner.borrow();
        let at = inner.schema.iter().position(|spec| spec.id == *column)?;
        let row = inner.rows.get(*inner.index.get(&id)?)?;
        Some(row.1.get(at).cloned().unwrap_or(Value::Null))
    }

    /// Adds a row at the end, its values one per column (missing ones
    /// null, extra ones dropped), under a new ID, never one used before.
    pub fn push(&self, mut values: Vec<Value>) -> RowId {
        let mut inner = self.inner.borrow_mut();
        values.resize(inner.schema.len(), Value::Null);
        let id = RowId(inner.next);
        inner.next = inner.next.saturating_add(1);
        let at = inner.rows.len();
        inner.index.insert(id, at);
        inner.rows.push((id, values.clone()));
        inner.pending.push(Edit::RestoreRow { row: id, values, before: None });
        drop(inner);
        self.wake();
        id
    }

    /// Sets a cell. False, and counted ([`skipped`](Self::skipped)),
    /// for a row or column the rows do not have.
    pub fn set(&self, id: RowId, column: &ColumnId, value: Value) -> bool {
        let mut inner = self.inner.borrow_mut();
        let found = inner.schema.iter().position(|spec| spec.id == *column);
        let row = inner.index.get(&id).copied();
        let cell = match (found, row) {
            (Some(at), Some(row)) => {
                inner.rows.get_mut(row).and_then(|(_, values)| values.get_mut(at))
            }
            _ => None,
        };
        let Some(cell) = cell else {
            inner.skipped += 1;
            return false;
        };
        *cell = value.clone();
        inner.pending.push(Edit::SetCell { row: id, column: column.clone(), value });
        drop(inner);
        self.wake();
        true
    }

    /// Removes a row. False, and counted, for one the rows do not have.
    pub fn remove(&self, id: RowId) -> bool {
        let mut inner = self.inner.borrow_mut();
        let Some(at) = inner.index.remove(&id) else {
            inner.skipped += 1;
            return false;
        };
        inner.rows.remove(at);
        inner.reindex(at);
        inner.pending.push(Edit::DeleteRow { row: id });
        drop(inner);
        self.wake();
        true
    }

    /// Replaces every row. A row given with an ID the rows hold keeps
    /// it, so a grid keeps its selection there; one with none or an
    /// unknown ID gets a new one. The IDs, in order.
    pub fn replace(&self, rows: Vec<(Option<RowId>, Vec<Value>)>) -> Vec<RowId> {
        let mut inner = self.inner.borrow_mut();
        let width = inner.schema.len();
        let mut kept = Vec::with_capacity(rows.len());
        for (id, mut values) in rows {
            values.resize(width, Value::Null);
            let id = match id.filter(|id| inner.index.contains_key(id)) {
                Some(id) if !kept.iter().any(|(at, _)| *at == id) => id,
                _ => {
                    let id = RowId(inner.next);
                    inner.next = inner.next.saturating_add(1);
                    id
                }
            };
            kept.push((id, values));
        }
        let ids = kept.iter().map(|(id, _)| *id).collect();
        inner.rows = kept;
        inner.reindex(0);
        inner.pending.clear();
        inner.reset = true;
        drop(inner);
        self.wake();
        ids
    }

    /// Changes the columns. Values follow their columns by ID; a new
    /// column is null. A grid bound to the rows takes them anew, its
    /// shown columns found again by ID.
    pub fn set_schema(&self, schema: Vec<ColumnSpec>) {
        let mut inner = self.inner.borrow_mut();
        let from: Vec<Option<usize>> = (schema.iter())
            .map(|spec| inner.schema.iter().position(|old| old.id == spec.id))
            .collect();
        for (_, values) in &mut inner.rows {
            let old = std::mem::take(values);
            *values = from
                .iter()
                .map(|at| at.and_then(|at| old.get(at).cloned()).unwrap_or(Value::Null))
                .collect();
        }
        inner.schema = schema;
        inner.pending.clear();
        inner.reset = true;
        drop(inner);
        self.wake();
    }

    /// Tells the grid bound, if it asked, that something waits.
    fn wake(&self) {
        let wake = self.inner.borrow().wake.clone();
        if let Some(wake) = wake {
            wake();
        }
    }

    /// How many changes named a row or column the rows do not have,
    /// and were ignored.
    pub fn skipped(&self) -> usize {
        self.inner.borrow().skipped
    }

    /// Every row as a table, under its own ID.
    pub fn to_table(&self) -> Table {
        self.inner.borrow().table()
    }
}

impl Drop for Inner {
    // The grid hears that the rows are gone.
    fn drop(&mut self) {
        if let Some(wake) = self.wake.take() {
            wake();
        }
    }
}

impl Inner {
    fn reindex(&mut self, from: usize) {
        if from == 0 {
            self.index.clear();
        }
        for (at, (id, _)) in self.rows.iter().enumerate().skip(from) {
            self.index.insert(*id, at);
        }
    }

    /// The rows as a table; a row the table refuses (past a limit or
    /// not of its column's type) is left out.
    fn table(&self) -> Table {
        let mut table = Table::new(self.schema.clone());
        for (id, values) in &self.rows {
            drop(table.restore(*id, values));
        }
        table
    }
}

impl Binding {
    /// What changed since the last take: the app's edits, the rows
    /// whole after a replace or a schema change, or, once, that the
    /// app dropped the rows. `None` when nothing did.
    pub fn take(&self) -> Option<BoundUpdate> {
        let Some(inner) = self.inner.upgrade() else {
            return (!self.told.replace(true)).then_some(BoundUpdate::Dropped);
        };
        let mut inner = inner.borrow_mut();
        if std::mem::take(&mut inner.reset) {
            inner.pending.clear();
            return Some(BoundUpdate::Reset(Box::new(inner.table())));
        }
        let edits = std::mem::take(&mut inner.pending);
        (!edits.is_empty()).then_some(BoundUpdate::Edits(edits))
    }

    /// Asks to be told, by `wake`, each time the app changes the rows,
    /// so the grid can draw again without being asked to. `wake` must
    /// not change the rows. One at a time: a later one replaces it.
    pub fn on_change(&self, wake: Rc<dyn Fn()>) {
        if let Some(inner) = self.inner.upgrade() {
            inner.borrow_mut().wake = Some(wake);
        }
    }

    /// Whether the app still has the rows.
    pub fn is_live(&self) -> bool {
        self.inner.strong_count() > 0
    }

    /// The rows whole, as [`BoundUpdate::Reset`] gives them; `None`
    /// once the app dropped them. What waits to be taken is dropped:
    /// the table holds it.
    pub fn table(&self) -> Option<Table> {
        let inner = self.inner.upgrade()?;
        let mut inner = inner.borrow_mut();
        inner.pending.clear();
        inner.reset = false;
        Some(inner.table())
    }

    /// Writes the grid's own changes back to the app's rows, which do
    /// not hand them back to the grid: cells set, rows added (their
    /// values read from `table`, the grid's store after the change)
    /// and deleted. A change to the columns takes the grid's columns
    /// and rows whole. Changes the rows already hold are passed over.
    pub fn write_back(&self, changes: &[Change], table: &Table) {
        let Some(inner) = self.inner.upgrade() else { return };
        let mut inner = inner.borrow_mut();
        for change in changes {
            match change {
                Change::Cell { row, column, new, .. } => {
                    let at = inner.schema.iter().position(|spec| spec.id == *column);
                    let row = inner.index.get(row).copied();
                    if let (Some(at), Some(row)) = (at, row)
                        && let Some(cell) =
                            inner.rows.get_mut(row).and_then(|(_, values)| values.get_mut(at))
                    {
                        *cell = new.clone();
                    }
                }
                Change::Inserted { row } if !inner.index.contains_key(row) => {
                    let Some(values) = table.row_of(*row).map(|at| table.row(at)) else { continue };
                    let at = inner.rows.len();
                    inner.index.insert(*row, at);
                    inner.rows.push((*row, values));
                    inner.next = inner.next.max(row.0.saturating_add(1));
                }
                Change::Deleted { row, .. } => {
                    if let Some(at) = inner.index.remove(row) {
                        inner.rows.remove(at);
                        inner.reindex(at);
                    }
                }
                Change::ColumnAdded { .. }
                | Change::ColumnDeleted { .. }
                | Change::ColumnMoved { .. }
                | Change::Retyped { .. }
                | Change::Renamed { .. } => {
                    inner.schema = table.specs().to_vec();
                    inner.rows = (0..table.len())
                        .filter_map(|at| Some((table.row_id(at)?, table.row(at))))
                        .collect();
                    inner.reindex(0);
                }
                _ => {}
            }
        }
    }
}
