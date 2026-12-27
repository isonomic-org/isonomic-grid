// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Changes that arrive from elsewhere, and the marks they leave on
//! cells.

use grid_core::{Change, Edit, RowId};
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
        self.follow_relations(&changes, cx);
        self.changed(cx);
        if self.editing.is_none() && !self.say_active_change(&changes) {
            self.say_batch(&changes);
        }
    }

    /// When a change from elsewhere reached the active cell, says its
    /// new value politely to assistive technology, since the flash is
    /// only seen: "Total is now 42". Returns whether it did.
    fn say_active_change(&mut self, changes: &[Change]) -> bool {
        let active = self.selection.active;
        let Some(id) = self.row_id(active.row) else { return false };
        let Some(spec) = self.spec(active.column) else { return false };
        let (column, title) = (spec.id.clone(), spec.title.clone());
        let reached = changes.iter().any(|change| {
            matches!(change, Change::Cell { row, column: c, .. } if *row == id && *c == column)
        });
        if reached {
            let text = self.cell_text(active.row, active.column);
            let text = if text.is_empty() { "empty".to_owned() } else { text };
            self.say(format!("{title} is now {text}"));
        }
        reached
    }

    /// Says what a batch from elsewhere changed, when it changed more
    /// than one cell or added or removed rows: "3 cells changed, 1 row
    /// added". One cell changed away from the active one is not said.
    fn say_batch(&mut self, changes: &[Change]) {
        let mut cells = std::collections::HashSet::new();
        let (mut added, mut removed) = (0usize, 0usize);
        for change in changes {
            match change {
                Change::Cell { row, column, .. } => {
                    cells.insert((*row, column));
                }
                Change::Inserted { .. } => added += 1,
                Change::Deleted { .. } => removed += 1,
                _ => {}
            }
        }
        let count = |n: usize, one: &str, many: &str, what: &str| match n {
            0 => None,
            1 => Some(format!("1 {one} {what}")),
            n => Some(format!("{n} {many} {what}")),
        };
        let cells = cells.len();
        let parts: Vec<String> = [
            count(
                if cells > 1 || added + removed > 0 { cells } else { 0 },
                "cell",
                "cells",
                "changed",
            ),
            count(added, "row", "rows", "added"),
            count(removed, "row", "rows", "removed"),
        ]
        .into_iter()
        .flatten()
        .collect();
        if !parts.is_empty() {
            self.say(parts.join(", "));
        }
    }

    /// Moves the host's clock on and drops flashes that ran out, and
    /// fades those still showing, unless the user asked for less
    /// motion. Says
    /// whether any are still showing, so the host knows to call again;
    /// [`GridState::next_expiry`] says when.
    pub fn tick(&mut self, now: u64, cx: &mut Context<Self>) -> bool {
        self.now = self.now.max(now);
        let before = self.marks.next_expiry();
        let left = self.marks.expire(self.now);
        // A fading flash is drawn again at each tick; a still one only
        // when it goes.
        if self.marks.next_expiry() != before || (left && !cx.reduce_motion()) {
            cx.notify();
        }
        left
    }

    /// What a cell of a row and schema column is drawn with: its mark
    /// (1 flashing, 2 pending, 3 failed) and how strong a flash is.
    /// A flash fades as its time runs out; with less motion it stays
    /// still and whole for the same time.
    pub(crate) fn paint_mark(&self, id: RowId, schema: usize, still: bool) -> (u8, f32) {
        let Some(spec) = self.table().specs().get(schema) else { return (0, 1.0) };
        match self.marks.mark(id, &spec.id, self.now) {
            Some(Mark::Flash) if still => (1, 1.0),
            Some(Mark::Flash) => (1, self.marks.flash_left(id, &spec.id, self.now).unwrap_or(1.0)),
            Some(Mark::Pending) => (2, 1.0),
            Some(Mark::Failed(_)) => (3, 1.0),
            _ => (0, 1.0),
        }
    }

    /// How strongly a cell's flash is drawn now, by view row and
    /// visible column: from 1 down as it fades, or 1 throughout with
    /// less motion. `None` when the cell is not flashing.
    pub fn cell_flash(&mut self, row: usize, column: usize, cx: &ui::App) -> Option<f32> {
        let id = self.row_id(row)?;
        match self.paint_mark(id, *self.columns.get(column)?, cx.reduce_motion()) {
            (1, fade) => Some(fade),
            _ => None,
        }
    }

    /// When the next flash runs out, on the host's clock.
    pub fn next_expiry(&self) -> Option<u64> {
        self.marks.next_expiry()
    }

    /// How long a change flashes, in milliseconds; zero for none. With
    /// less motion asked for ([`ui::App::reduce_motion`]) a flash does
    /// not fade: the cell keeps a still mark for the same time.
    pub fn set_flash_ms(&mut self, flash_ms: u64, cx: &mut Context<Self>) {
        self.marks.set_flash_ms(flash_ms);
        cx.notify();
    }

    /// The marks on cells: changed, pending and failed, as the grid
    /// draws them.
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
