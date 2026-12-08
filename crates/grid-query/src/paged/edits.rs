// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Edits against a paged source: shown at once, sent as one batch,
//! and kept or put back by the source's answer.

use grid_core::{Change, ColumnId, Edit, RequestId, RowId, SourceError, SourceRequest, Value};

use super::PagedRows;

/// One cell a batch set, with the value before and after.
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

/// The source's answer to a batch of edits.
#[derive(Debug, PartialEq)]
pub struct Settled {
    /// The batch, as [`PagedRows::send`] named it.
    pub id: RequestId,
    /// What the batch showed before the answer: one change per cell
    /// it set, in order.
    pub shown: Vec<Change>,
    /// What the source changed; or why it refused, and then the cells
    /// are back as they were.
    pub outcome: Result<Vec<Change>, SourceError>,
}

impl PagedRows {
    /// Sends a batch of edits, which the source takes all or nothing.
    /// Cell edits show at once and are returned as changes; row edits
    /// show when the source confirms them. The answer comes from
    /// [`poll`](Self::poll) under the ID returned.
    ///
    /// Refused, with nothing shown or sent: a source that takes no
    /// edits, an unknown column, a value of the wrong type, and a
    /// cell of a row that is not loaded.
    pub fn send(&mut self, edits: &[Edit]) -> Result<(RequestId, Vec<Change>), SourceError> {
        if !self.source.capabilities().edit {
            return Err(SourceError::Unsupported("edits"));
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
        let mut patches = Vec::with_capacity(cells.len());
        for (position, row, column, id, new) in cells {
            if let Some(old) = self.cache.set(position, column, new.clone()) {
                patches.push(Patch { row, column, id, old, new });
            }
        }
        let shown = changes(&patches);
        let id = self.id();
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
    fn reorders(&self) -> bool {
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
                None => self.set_loaded(*row, index, new),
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
                    if let Some(later) = later {
                        later.old = patch.old.clone();
                    } else {
                        self.put_back(patch);
                    }
                }
            }
        }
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

    /// Shows again, over a block that just arrived, the cells of
    /// batches the source has not answered.
    pub(super) fn overlay(&mut self, block: usize) {
        let size = self.config.block_rows;
        let mut patches = Vec::new();
        for patch in self.sent.values().flat_map(|sent| &sent.cells) {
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
