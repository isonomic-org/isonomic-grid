// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Adding, removing and moving rows in batches.
//!
//! A batch works on a linked list over the table's rows, so each step
//! costs the same however long the table is, and the columns are laid
//! out again once at the end. A refused batch changes nothing.

use std::collections::HashMap;

use crate::table::{check_restored, take_id};
use crate::{Change, Column, Edit, RowId, SourceError, Table, Value};

const NONE: usize = usize::MAX;

/// Where a row of the new order comes from.
#[derive(Clone, Copy, Debug)]
pub(crate) enum Slot {
    /// A row of the table as it was, by position.
    Old(usize),
    /// A row the batch added, by its place among them.
    New(usize),
}

/// The rows as a doubly linked list. Nodes below the table's length
/// are its rows; later nodes are rows the batch added.
struct Links {
    prev: Vec<usize>,
    next: Vec<usize>,
    alive: Vec<bool>,
    head: usize,
    tail: usize,
}

impl Links {
    fn new(len: usize) -> Self {
        let prev = (0..len).map(|at| if at == 0 { NONE } else { at - 1 }).collect();
        let next = (0..len).map(|at| if at + 1 == len { NONE } else { at + 1 }).collect();
        let (head, tail) = if len == 0 { (NONE, NONE) } else { (0, len - 1) };
        Self { prev, next, alive: vec![true; len], head, tail }
    }

    fn unlink(&mut self, node: usize) {
        let (prev, next) = (self.prev[node], self.next[node]);
        if prev == NONE {
            self.head = next
        } else {
            self.next[prev] = next
        }
        if next == NONE {
            self.tail = prev
        } else {
            self.prev[next] = prev
        }
        self.prev[node] = NONE;
        self.next[node] = NONE;
    }

    /// Links a node in before `anchor`, or at the end for [`NONE`].
    fn link_before(&mut self, node: usize, anchor: usize) {
        let prev = if anchor == NONE { self.tail } else { self.prev[anchor] };
        self.prev[node] = prev;
        self.next[node] = anchor;
        if prev == NONE {
            self.head = node
        } else {
            self.next[prev] = node
        }
        if anchor == NONE { self.tail = node } else { self.prev[anchor] = node }
    }

    fn add(&mut self) -> usize {
        self.prev.push(NONE);
        self.next.push(NONE);
        self.alive.push(true);
        self.alive.len() - 1
    }
}

/// A batch in progress.
struct Batch<'t> {
    table: &'t Table,
    links: Links,
    /// The rows added, as node `len + k`.
    fresh: Vec<(RowId, Vec<Value>)>,
    /// Added rows' nodes, by ID; the newest wins.
    added: HashMap<RowId, usize>,
    rows: usize,
    next_id: u64,
}

impl Batch<'_> {
    fn find(&self, id: RowId) -> Option<usize> {
        let node = match self.added.get(&id) {
            Some(node) => *node,
            None => self.table.row_of(id)?,
        };
        self.links.alive[node].then_some(node)
    }

    fn id_of(&self, node: usize) -> Option<RowId> {
        let len = self.table.len();
        match node {
            NONE => None,
            node if node < len => Some(self.table.ids[node]),
            node => Some(self.fresh[node - len].0),
        }
    }

    fn values_of(&self, node: usize) -> Vec<Value> {
        let len = self.table.len();
        if node < len { self.table.row(node) } else { self.fresh[node - len].1.clone() }
    }

    /// The node to link before: the row named if it is in the table,
    /// else the end.
    fn anchor(&self, before: Option<RowId>) -> usize {
        before.and_then(|id| self.find(id)).unwrap_or(NONE)
    }

    fn checked(&self, values: &[Value]) -> Result<Vec<Value>, SourceError> {
        if self.rows >= self.table.limits.rows {
            return Err(SourceError::Limit("rows"));
        }
        let width = self.table.specs.len();
        if values.len() > width {
            return Err(SourceError::UnknownColumn);
        }
        for (column, value) in values.iter().enumerate() {
            self.table.check(column, value)?;
        }
        let mut values = values.to_vec();
        values.resize(width, Value::Null);
        Ok(values)
    }

    fn add(&mut self, id: RowId, values: Vec<Value>, before: Option<RowId>) -> Change {
        let anchor = self.anchor(before);
        let node = self.links.add();
        self.links.link_before(node, anchor);
        self.fresh.push((id, values));
        self.added.insert(id, node);
        self.rows += 1;
        Change::Inserted { row: id }
    }

    fn step(&mut self, edit: &Edit) -> Result<Option<Change>, SourceError> {
        Ok(Some(match edit {
            Edit::SetCell { .. } => return Err(SourceError::Unsupported("a cell edit here")),
            edit if edit.is_schema() => {
                return Err(SourceError::Unsupported("a schema edit here"));
            }
            Edit::InsertRow { values, before } => {
                let values = self.checked(values)?;
                let id = take_id(&mut self.next_id)?;
                self.add(id, values, *before)
            }
            Edit::RestoreRow { row, values, before } => {
                check_restored(*row)?;
                if self.find(*row).is_some() {
                    return Err(SourceError::Conflict);
                }
                let values = self.checked(values)?;
                self.next_id = self.next_id.max(row.0 + 1);
                self.add(*row, values, *before)
            }
            Edit::DeleteRow { row } => {
                let node = self.find(*row).ok_or(SourceError::UnknownRow(*row))?;
                let before = self.id_of(self.links.next[node]);
                let values = self.values_of(node);
                self.links.unlink(node);
                self.links.alive[node] = false;
                self.rows -= 1;
                Change::Deleted { row: *row, values, before }
            }
            Edit::MoveRow { row, before } => {
                let node = self.find(*row).ok_or(SourceError::UnknownRow(*row))?;
                let anchor = self.anchor(*before);
                let next = self.links.next[node];
                if anchor == node || anchor == next {
                    return Ok(None);
                }
                let from = self.id_of(next);
                self.links.unlink(node);
                self.links.link_before(node, anchor);
                Change::Moved { row: *row, from, to: self.id_of(anchor) }
            }
            _ => return Err(SourceError::Unsupported("this edit here")),
        }))
    }
}

impl Table {
    /// Applies a batch of row insertions, deletions, restorations and
    /// moves, in order, all or nothing. A row named as the place to put
    /// another that is not in the table means the end. Cell edits are
    /// refused here. IDs handed out stay spent even when the batch is
    /// refused.
    pub fn restructure(&mut self, edits: &[Edit]) -> Result<Vec<Change>, SourceError> {
        // One row deleted: moving the cells after it down one is
        // cheaper than laying every column out again.
        if let [Edit::DeleteRow { row }] = edits {
            let at = self.row_of(*row).ok_or(SourceError::UnknownRow(*row))?;
            let before = self.row_id(at + 1);
            let values = self.remove(*row)?;
            return Ok(vec![Change::Deleted { row: *row, values, before }]);
        }
        let len = self.len();
        let mut batch = Batch {
            table: self,
            links: Links::new(len),
            fresh: Vec::new(),
            added: HashMap::new(),
            rows: len,
            next_id: self.next_id,
        };
        let mut changes = Vec::with_capacity(edits.len());
        for edit in edits {
            match batch.step(edit) {
                Ok(change) => changes.extend(change),
                Err(error) => {
                    self.next_id = batch.next_id;
                    return Err(error);
                }
            }
        }
        if changes.is_empty() {
            return Ok(changes);
        }
        let mut order = Vec::with_capacity(batch.rows);
        let mut ids = Vec::with_capacity(batch.rows);
        let mut node = batch.links.head;
        while node != NONE {
            order.push(if node < len { Slot::Old(node) } else { Slot::New(node - len) });
            ids.extend(batch.id_of(node));
            node = batch.links.next[node];
        }
        let (fresh, next_id) = (std::mem::take(&mut batch.fresh), batch.next_id);
        for (at, column) in self.columns.iter_mut().enumerate() {
            let values: Vec<&Value> = fresh.iter().map(|(_, row)| &row[at]).collect();
            let old = std::mem::replace(column, Column::Other(Vec::new()));
            *column = old.gather(&order, &values);
        }
        let ascending = ids.windows(2).all(|pair| pair[0] < pair[1]);
        self.ids = ids;
        self.set_index(ascending);
        // Rows added here are derived where they now sit.
        if self.specs.iter().any(|spec| spec.derived.is_some()) {
            let added = order.iter().enumerate().filter(|(_, slot)| matches!(slot, Slot::New(_)));
            for row in added.map(|(at, _)| at).collect::<Vec<_>>() {
                self.derive_row(row);
            }
        }
        self.next_id = next_id;
        self.version += 1;
        Ok(changes)
    }
}
