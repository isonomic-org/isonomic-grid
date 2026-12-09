// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Edits against a paged source: shown at once, sent as one batch,
//! and kept or put back by the source's answer, or held as refused
//! until put back.

use std::collections::HashMap;

use grid_core::{Change, ColumnId, Edit, RequestId, RowId, SourceError, SourceRequest, Value};

use super::PagedRows;

/// One cell a batch set, with the value before and after.
#[derive(Clone)]
struct Patch {
    row: RowId,
    column: usize,
    id: ColumnId,
    old: Value,
    new: Value,
}

/// A batch sent and not yet answered.
pub(super) struct Sent {
    cells: Vec<Patch>,
    /// It adds, removes or moves rows.
    structural: bool,
}

impl Sent {
    /// Whether the batch may move rows: it adds, removes or moves
    /// them, or sets cells while `reorders`.
    pub(super) fn moves(&self, reorders: bool) -> bool {
        self.structural || (reorders && !self.cells.is_empty())
    }
}

/// A cell by row ID and its column's place in the schema.
type Key = (RowId, usize);

/// Refused cells that keep showing the refused value, and the newest
/// batch over each cell while one is unanswered.
#[derive(Default)]
pub(super) struct Held {
    /// Refusals are held rather than put back at once.
    on: bool,
    /// Each held cell: `old` is what the source holds, `new` what it
    /// refused.
    cells: HashMap<Key, Patch>,
    latest: HashMap<Key, RequestId>,
}

/// The source's answer to a batch of edits.
#[derive(Debug, PartialEq)]
pub struct Settled {
    /// The batch, as [`PagedRows::send`] named it.
    pub id: RequestId,
    /// What the batch showed before the answer: one change per cell
    /// it set, in order.
    pub shown: Vec<Change>,
    /// What the source changed; or why it refused, and then the cells
    /// are back as they were, or held (see
    /// [`PagedRows::hold_refused`]).
    pub outcome: Result<Vec<Change>, SourceError>,
}

impl PagedRows {
    /// Sends a batch of edits, which the source takes all or nothing.
    /// Cell edits show at once and are returned as changes; row edits
    /// show when the source confirms them. The answer comes from
    /// [`poll`](Self::poll) under the ID returned.
    ///
    /// Refused, with nothing shown or sent: a source that takes no
    /// edits, a grouped view, an unknown column, a value of the wrong
    /// type, and a cell of a row that is not loaded.
    pub fn send(&mut self, edits: &[Edit]) -> Result<(RequestId, Vec<Change>), SourceError> {
        if !self.source.capabilities().edit {
            return Err(SourceError::Unsupported("edits"));
        }
        if self.groups.is_some() {
            return Err(SourceError::Unsupported("edits in a grouped view"));
        }
        let schema = self.source.schema();
        let typed = |values: &[Value]| {
            if values.len() > schema.len() {
                return Err(SourceError::Limit("values in a row"));
            }
            match schema.iter().zip(values).find(|(spec, value)| !spec.ty.accepts(value)) {
                Some((spec, _)) => Err(SourceError::WrongType(spec.id.clone())),
                None => Ok(()),
            }
        };
        let mut cells = Vec::new();
        for edit in edits {
            match edit {
                Edit::SetCell { row, column, value } => {
                    let index = schema
                        .iter()
                        .position(|spec| spec.id == *column)
                        .ok_or(SourceError::UnknownColumn)?;
                    if !schema[index].ty.accepts(value) {
                        return Err(SourceError::WrongType(column.clone()));
                    }
                    let position =
                        self.cache.position_of(*row).ok_or(SourceError::UnknownRow(*row))?;
                    cells.push((position, *row, index, column.clone(), value.clone()));
                }
                Edit::InsertRow { values, .. } | Edit::RestoreRow { values, .. } => typed(values)?,
                Edit::DeleteRow { .. } | Edit::MoveRow { .. } => {}
            }
        }
        let request = self.id();
        let mut patches = Vec::with_capacity(cells.len());
        for (position, row, column, id, new) in cells {
            if let Some(shown) = self.cache.set(position, column, new.clone()) {
                // Typed again over a refused value: what the source
                // holds is what there was before.
                let held = self.held.cells.remove(&(row, column));
                let old = held.map_or(shown, |held| held.old);
                self.held.latest.insert((row, column), request);
                patches.push(Patch { row, column, id, old, new });
            }
        }
        let shown = changes(&patches);
        let id = request;
        let structural = edits.iter().any(Edit::is_structural);
        self.sent.insert(id, Sent { cells: patches, structural });
        self.source.start(id, SourceRequest::Apply(edits.to_vec()));
        self.version += 1;
        Ok((id, shown))
    }

    /// The first batch not yet answered that set this cell, if one
    /// did.
    fn pending(&mut self, row: RowId, column: usize) -> Option<&mut Patch> {
        let mut cells = self.sent.values_mut().flat_map(|sent| &mut sent.cells);
        cells.find(|patch| patch.row == row && patch.column == column)
    }

    /// Whether a changed cell can move its row or drop it from view.
    pub(super) fn reorders(&self) -> bool {
        self.query.filter.is_some()
            || !self.query.search.trim().is_empty()
            || !self.query.sort.is_empty()
    }

    fn set_loaded(&mut self, row: RowId, column: usize, value: &Value) {
        if let Some(position) = self.cache.position_of(row) {
            self.cache.set(position, column, value.clone());
        }
    }

    /// Takes in changes: a cell with no edit waiting takes the new
    /// value. Says whether rows may have moved, come or gone.
    fn take(&mut self, changes: &[Change]) -> bool {
        let mut moved = false;
        for change in changes {
            let Change::Cell { row, column, new, .. } = change else {
                if let Change::Deleted { row, .. } = change {
                    self.held.cells.retain(|(at, _), _| at != row);
                }
                moved = true;
                continue;
            };
            let index = self.source.schema().iter().position(|spec| spec.id == *column);
            let Some(index) = index else { continue };
            match self.pending(*row, index) {
                // The edit waiting stays on screen. If it is refused
                // this is the value to go back to; either way the
                // rows are fetched again when no edit waits.
                Some(patch) => {
                    patch.old = new.clone();
                    self.unsure = true;
                }
                None => {
                    // The source's value replaces a refused one.
                    self.held.cells.remove(&(*row, index));
                    self.set_loaded(*row, index, new);
                }
            }
        }
        moved || (self.reorders() && !changes.is_empty())
    }

    pub(super) fn changed_elsewhere(&mut self, changes: &[Change]) {
        if self.take(changes) {
            self.reload();
        }
    }

    pub(super) fn settle(
        &mut self,
        id: RequestId,
        sent: Sent,
        outcome: Result<Vec<Change>, SourceError>,
    ) -> Settled {
        let shown = changes(&sent.cells);
        match &outcome {
            Ok(changes) => {
                // The source's answer decides what the cells hold.
                if self.take(changes) || sent.structural {
                    self.reload();
                }
            }
            Err(_) => {
                for patch in sent.cells.iter().rev() {
                    // A later batch over the same cell now puts back
                    // what was there before this one.
                    let later = self.sent.values_mut().flat_map(|sent| &mut sent.cells).find(|p| {
                        p.row == patch.row && p.column == patch.column && p.old.same_key(&patch.new)
                    });
                    let key = (patch.row, patch.column);
                    let newest = self.held.latest.get(&key) == Some(&id);
                    let held = self.held.cells.get_mut(&key);
                    if let Some(later) = later {
                        later.old = patch.old.clone();
                    } else if newest && self.held.on {
                        self.held.cells.insert(key, patch.clone());
                    } else if let Some(held) = held.filter(|held| held.old.same_key(&patch.new)) {
                        // A later refusal shows here: going back goes
                        // to what the source holds.
                        held.old = patch.old.clone();
                    } else {
                        self.put_back(patch);
                    }
                }
            }
        }
        self.held.latest.retain(|_, newest| *newest != id);
        if self.unsure && self.sent.is_empty() {
            self.reload();
        }
        Settled { id, shown, outcome }
    }

    fn put_back(&mut self, patch: &Patch) {
        let Some(position) = self.cache.position_of(patch.row) else { return };
        let holds = self.cache.row(position).and_then(|row| row.values.get(patch.column));
        if holds.is_some_and(|value| value.same_key(&patch.new)) {
            self.cache.set(position, patch.column, patch.old.clone());
        }
    }

    /// Keeps the cells of a refused batch showing the values refused,
    /// until each is put back with [`release`](Self::release), typed
    /// again, or given a value by the source or by someone else; a
    /// row deleted takes its cells with it. Off at first: a refusal
    /// puts the old values back at once. Turning it off puts back
    /// every cell held.
    pub fn hold_refused(&mut self, hold: bool) {
        self.held.on = hold;
        if !hold {
            for (_, patch) in std::mem::take(&mut self.held.cells) {
                self.put_back(&patch);
            }
            self.version += 1;
        }
    }

    /// Whether a refused cell is held, showing the value refused.
    pub fn is_held(&self, row: RowId, column: &ColumnId) -> bool {
        let index = self.source.schema().iter().position(|spec| spec.id == *column);
        index.is_some_and(|index| self.held.cells.contains_key(&(row, index)))
    }

    /// Puts back what the source holds in a held cell, and stops
    /// holding it. Says whether the cell was held.
    pub fn release(&mut self, row: RowId, column: &ColumnId) -> bool {
        let index = self.source.schema().iter().position(|spec| spec.id == *column);
        let Some(patch) = index.and_then(|index| self.held.cells.remove(&(row, index))) else {
            return false;
        };
        self.put_back(&patch);
        self.version += 1;
        true
    }

    /// Shows again, over a block that just arrived, the cells of
    /// batches the source has not answered and the refused cells
    /// held.
    pub(super) fn overlay(&mut self, block: usize) {
        let size = self.config.block_rows;
        let mut patches = Vec::new();
        let held = self.held.cells.values();
        for patch in self.sent.values().flat_map(|sent| &sent.cells).chain(held) {
            if let Some(position) = self.cache.position_of(patch.row)
                && position / size == block
            {
                patches.push((position, patch.column, patch.new.clone()));
            }
        }
        for (position, column, value) in patches {
            self.cache.set(position, column, value);
        }
    }
}

fn changes(patches: &[Patch]) -> Vec<Change> {
    patches
        .iter()
        .map(|patch| Change::Cell {
            row: patch.row,
            column: patch.id.clone(),
            old: patch.old.clone(),
            new: patch.new.clone(),
        })
        .collect()
}
