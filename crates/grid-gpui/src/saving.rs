// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Edits the host saves elsewhere and answers later. An edit shows at
//! once; its cells are pending until the host says whether the save
//! went through, and failed, with the reason, if it did not.

use std::collections::HashMap;

use grid_core::{Change, ColumnId, DataSource, Edit, RowId, SourceError, Value};
use grid_interact::{Mark, Ticket};
use grid_query::ViewRow;
use ui::Context;

use crate::state::{GridEvent, GridState};

/// What this view changed, handed to the host to save. The host
/// answers with [`GridState::settle_changes`] and the ticket.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Outgoing {
    /// What the host answers with.
    pub ticket: Ticket,
    /// The changes, oldest first, as [`GridState::take_changes`] gives
    /// them.
    pub changes: Vec<Change>,
}

impl GridState {
    /// Takes what this view changed since the last call, as
    /// [`take_changes`](Self::take_changes) does, and marks the cells
    /// it set as pending until the host answers with
    /// [`settle_changes`](Self::settle_changes). `None` when nothing
    /// changed. A host that saves to a store that answers later calls
    /// this on [`GridEvent::Changed`] instead of `take_changes`.
    pub fn send_changes(&mut self, cx: &mut Context<Self>) -> Option<Outgoing> {
        let changes = self.drain_changes();
        if changes.is_empty() {
            return None;
        }
        // A cell set twice in one batch goes back to its first value.
        let mut old: HashMap<(RowId, ColumnId), Value> = HashMap::new();
        let mut edits = Vec::new();
        for change in &changes {
            if let Change::Cell { row, column, old: was, new } = change {
                old.entry((*row, column.clone())).or_insert_with(|| was.clone());
                edits.push(Edit::SetCell { row: *row, column: column.clone(), value: new.clone() });
            }
        }
        let ticket = self.marks.send(&edits, |row, column| {
            old.get(&(row, column.clone())).cloned().unwrap_or(Value::Null)
        });
        self.sent.insert(ticket, changes.clone());
        cx.notify();
        Some(Outgoing { ticket, changes })
    }

    /// The host's answer for changes it was sent. `Ok` clears their
    /// pending marks. `Err` with the store's reason marks the cells
    /// they set as failed: they keep the refused value until the user
    /// or the host dismisses the failure, which puts the old value
    /// back. Rows the changes added, deleted or moved are put back at
    /// once, since no cell can carry their failure, and undo and redo
    /// are cleared, since their steps name those rows as they were. A
    /// [`GridEvent::Refused`] gives the reason. An unknown or already
    /// answered ticket is ignored.
    pub fn settle_changes(
        &mut self,
        ticket: Ticket,
        outcome: Result<(), String>,
        cx: &mut Context<Self>,
    ) {
        let Some(changes) = self.sent.remove(&ticket) else { return };
        // A cell whose failure was dismissed under this batch takes
        // the value it saved.
        self.flush_changes();
        let follow = self.marks.settle(ticket, outcome.clone());
        self.put_back_present(&follow, cx);
        let Err(why) = outcome else {
            if follow.is_empty() {
                cx.notify();
            } else {
                self.changed(cx);
            }
            return;
        };
        let rows: Vec<Change> =
            changes.into_iter().filter(|change| !matches!(change, Change::Cell { .. })).collect();
        let back = Change::undo_all(&rows);
        if !back.is_empty() {
            match self.apply_outside(&back) {
                Ok(done) => {
                    self.forget_deleted(&done);
                    self.log.clear();
                }
                Err(error) => {
                    cx.emit(GridEvent::Refused(format!("could not put rows back: {error}")))
                }
            }
        }
        cx.emit(GridEvent::Refused(format!("not saved: {why}")));
        self.changed(cx);
    }

    /// How many batches of changes the host has not answered yet, for
    /// a "saving" indicator.
    pub fn unsaved(&self) -> usize {
        self.sent.len()
    }

    /// Why a cell's change was not saved, by view row and visible
    /// column, while its failure shows. Reads the rows as last drawn,
    /// so it needs no update; a filter tried out since does not hide
    /// it.
    pub fn failure(&self, row: usize, column: usize) -> Option<String> {
        let id = match &self.paged {
            Some(paged) => paged.rows.row_id(row)?,
            None => match self.shown.rows.get(row) {
                Some(ViewRow::Data { id, .. }) => *id,
                _ => return None,
            },
        };
        let column = &self.spec(column)?.id;
        match self.marks.mark(id, column, self.now)? {
            Mark::Failed(why) => Some(why.to_owned()),
            _ => None,
        }
    }

    /// Why the active cell's change was not saved, while it shows.
    pub fn active_failure(&self) -> Option<String> {
        let active = self.selection.active;
        self.failure(active.row, active.column)
    }

    /// Dismisses a cell's failure, by view row and visible column, and
    /// puts back the value the store still holds. It is not a step of
    /// undo and is not handed to the host, which never took the
    /// refused value. `false` when the cell shows no failure. Over a
    /// paged source nothing is sent: the cell shows again what it
    /// showed before the refused batch.
    pub fn dismiss_failure(&mut self, row: usize, column: usize, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.row_id(row) else { return false };
        let Some(column) = self.spec(column).map(|spec| spec.id.clone()) else { return false };
        self.flush_changes();
        let Some(edit) = self.marks.dismiss(id, &column) else { return false };
        self.put_back(&[edit], cx);
        self.changed(cx);
        true
    }

    /// Dismisses every failure, as [`dismiss_failure`](Self::dismiss_failure)
    /// does for one, and says how many there were.
    pub fn dismiss_failures(&mut self, cx: &mut Context<Self>) -> usize {
        self.flush_changes();
        let cells = self.marks.failed_cells();
        let edits: Vec<Edit> =
            cells.iter().filter_map(|(row, column)| self.marks.dismiss(*row, column)).collect();
        self.put_back_present(&edits, cx);
        if !cells.is_empty() {
            self.changed(cx);
        }
        cells.len()
    }

    /// Puts back stored values on the rows still there; a row gone
    /// since has nothing to put back.
    fn put_back_present(&mut self, edits: &[Edit], cx: &mut Context<Self>) {
        for edit in edits {
            if let Edit::SetCell { row, .. } = edit
                && (self.is_paged() || self.table().row_of(*row).is_some())
            {
                self.put_back(std::slice::from_ref(edit), cx);
            }
        }
    }

    /// Puts back a dismissed failure's stored value, saying so when
    /// the cell no longer takes it.
    fn put_back(&mut self, edits: &[Edit], cx: &mut Context<Self>) {
        if let Some(paged) = &mut self.paged {
            // The rows hold the value to go back to.
            for edit in edits {
                if let Edit::SetCell { row, column, .. } = edit {
                    paged.rows.release(*row, column);
                }
            }
            return;
        }
        let version = self.table().version();
        if let Err(error) = self.apply_outside(edits) {
            self.after_refused(version, cx);
            cx.emit(GridEvent::Refused(format!("could not put the saved value back: {error}")));
        }
    }

    /// Applies edits outside this view's undo and outside what is
    /// handed to the host, keeping the view's own changes for it.
    pub(crate) fn apply_outside(&mut self, edits: &[Edit]) -> Result<Vec<Change>, SourceError> {
        self.flush_changes();
        let changes = DataSource::apply(&mut self.source, edits)?;
        drop(DataSource::changes(&mut self.source));
        Ok(changes)
    }

    /// Drops the marks of rows these changes deleted.
    pub(crate) fn forget_deleted(&mut self, changes: &[Change]) {
        for change in changes {
            if let Change::Deleted { row, .. } = change {
                self.marks.forget(*row);
            }
        }
    }
}
