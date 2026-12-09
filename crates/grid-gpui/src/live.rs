// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Changes that arrive from elsewhere, and the marks they leave on
//! cells.

use grid_core::{Change, Edit};
use grid_interact::{CellMarks, Mark};
use ui::Context;

use crate::state::{GridEvent, GridState};

impl GridState {
    /// Applies edits made by someone else: another user, or the host
    /// itself. They are not steps of this view's undo, and the columns'
    /// rules are not checked, since the source has taken them. The
    /// cells and rows they change flash for the marks' flash time from
    /// `now`, the host's clock in milliseconds. An open editor keeps
    /// its text; when its cell changed, a [`GridEvent::Notice`] says so
    /// and the commit asks the user to choose.
    pub fn receive(&mut self, edits: &[Edit], now: u64, cx: &mut Context<Self>) {
        self.now = self.now.max(now);
        let version = self.table().version();
        let changes = match self.apply_outside(edits) {
            Ok(changes) => changes,
            Err(error) => {
                self.after_refused(version, cx);
                cx.emit(GridEvent::Refused(format!("a change from elsewhere failed: {error}")));
                return;
            }
        };
        // A newer value is what the store holds: it replaces a refused
        // or pending one, and later answers leave it.
        self.marks.replaced(&changes);
        self.marks.flash(&changes, now);
        // The editor's own row ID: the rows are not worked out again yet.
        let edited =
            self.editing.as_ref().and_then(|editing| Some((editing.row?, editing.cell.column)));
        if let Some((row, column)) = edited
            && let Some(id) = self.spec(column).map(|spec| spec.id.clone())
            && changes.iter().any(|change| {
                matches!(change, Change::Cell { row: at, column: c, .. } if *at == row && *c == id)
            })
        {
            cx.emit(GridEvent::Notice("a newer value arrived in the cell being edited".into()));
        }
        self.changed(cx);
    }

    /// Moves the host's clock on and drops flashes that ran out. Says
    /// whether any are still showing, so the host knows to call again;
    /// [`GridState::next_expiry`] says when.
    pub fn tick(&mut self, now: u64, cx: &mut Context<Self>) -> bool {
        self.now = self.now.max(now);
        let before = self.marks.next_expiry();
        let left = self.marks.expire(self.now);
        if self.marks.next_expiry() != before {
            cx.notify();
        }
        left
    }

    /// When the next flash runs out, on the host's clock.
    pub fn next_expiry(&self) -> Option<u64> {
        self.marks.next_expiry()
    }

    /// How long a change flashes, in milliseconds; zero for none, for
    /// a user who asked for less motion.
    pub fn set_flash_ms(&mut self, flash_ms: u64, cx: &mut Context<Self>) {
        self.marks.set_flash_ms(flash_ms);
        cx.notify();
    }

    /// The marks on cells, for a host that sends edits to a source
    /// that answers later and records them there.
    pub fn marks(&self) -> &CellMarks {
        &self.marks
    }

    /// The marks, to record edits sent to a source that answers later
    /// ([`CellMarks::send`] and [`CellMarks::settle`]). A host saves
    /// through [`send_changes`](Self::send_changes) and
    /// [`settle_changes`](Self::settle_changes), which keep the marks in
    /// step with the edits the grid sent; marks changed here are not.
    #[doc(hidden)]
    pub fn marks_mut(&mut self) -> &mut CellMarks {
        &mut self.marks
    }

    /// The mark a cell shows now, by view row and visible column.
    pub fn cell_mark(&mut self, row: usize, column: usize) -> Option<Mark<'_>> {
        let id = self.row_id(row)?;
        let spec = self.table().specs().get(*self.columns.get(column)?)?;
        let column = spec.id.clone();
        self.marks.mark(id, &column, self.now)
    }
}
