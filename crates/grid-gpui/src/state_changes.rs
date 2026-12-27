// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the grid's edits leave for the host to save, and the steps of
//! undo and redo through them.

use grid_core::Change;
use ui::Context;

use crate::state::GridState;

impl GridState {
    /// What this view changed in its data since the last call, oldest
    /// first: edits, pastes, fills, clears, rows added, deleted and
    /// moved, and undo and redo. Changes given to
    /// [`receive`](Self::receive) are not among them, since they came
    /// from elsewhere. A host that saves the data elsewhere calls this
    /// on [`GridEvent::Changed`] and writes what it gets.
    /// Changes taken this way are the host's to save without a ticket,
    /// so a cell's pending or failed mark from an earlier
    /// [`send_changes`](Self::send_changes) goes with them.
    pub fn take_changes(&mut self) -> Vec<Change> {
        let changes = self.drain_changes();
        self.marks.replaced(&changes);
        changes
    }

    /// What this view changed and has not handed over, taken.
    pub(crate) fn drain_changes(&mut self) -> Vec<Change> {
        self.flush_changes();
        std::mem::take(&mut self.outbox)
    }

    /// Moves this view's own changes from the source into the outbox,
    /// telling the marks which cells changed here since last sent.
    pub(crate) fn flush_changes(&mut self) {
        let changes = grid_core::DataSource::changes(&mut self.source);
        self.write_bound(&changes);
        self.marks.edited(&changes);
        self.outbox.extend(changes);
    }

    /// Whether there is a step to undo.
    pub fn can_undo(&self) -> bool {
        self.paged.as_ref().map_or_else(|| self.log.can_undo(), |paged| paged.log.can_undo())
    }

    /// Whether there is a step to redo.
    pub fn can_redo(&self) -> bool {
        self.paged.as_ref().map_or_else(|| self.log.can_redo(), |paged| paged.log.can_redo())
    }

    /// Takes back the last step. When the source refuses, as when a
    /// row it names was deleted elsewhere, it says so with a
    /// [`GridEvent::Refused`] and the step stays to try again. A paged
    /// source answers later; a refusal then puts the step back.
    pub fn undo(&mut self, cx: &mut Context<Self>) {
        let (done, version) = (self.step_paged(true, cx), self.table().version());
        match done.unwrap_or_else(|| self.log.undo(&mut self.source).map(|step| step.is_some())) {
            Ok(true) => self.changed(cx),
            Ok(false) => {}
            Err(error) => self.refused_step("undo", version, &error, cx),
        }
    }

    /// Makes the last undone step again; a refusal is reported as
    /// [`undo`](Self::undo)'s is.
    pub fn redo(&mut self, cx: &mut Context<Self>) {
        let (done, version) = (self.step_paged(false, cx), self.table().version());
        match done.unwrap_or_else(|| self.log.redo(&mut self.source).map(|step| step.is_some())) {
            Ok(true) => self.changed(cx),
            Ok(false) => {}
            Err(error) => self.refused_step("redo", version, &error, cx),
        }
    }
}
