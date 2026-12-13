// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rows selected as rows, by ID, apart from the cell selection: an
//! optional column of boxes before the cells, pinned at the start,
//! one per data row and one in the header for every row the view
//! matches. Selecting every row is held as "all but these", so it
//! never lists the rows of a big or paged table. Deleting and moving
//! rows act on these rows when any are selected.

use grid_core::RowId;
use grid_interact::RowSelection;
use grid_query::ViewRow;
use ui::Context;

use crate::state::GridState;

/// How many rows a box stands for are selected: all, some or none.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub enum CheckState {
    /// None of them.
    #[default]
    Empty,
    /// Some, not all.
    Mixed,
    /// All of them.
    Checked,
}

/// The rows selected as rows, and the column of boxes that shows them.
#[derive(Clone, Debug, Default)]
pub(crate) struct RowChecks {
    /// Whether the column of boxes is drawn.
    pub(crate) shown: bool,
    pub(crate) rows: RowSelection,
    /// The row last ticked or unticked, which a Shift press runs from.
    pub(crate) anchor: Option<RowId>,
    /// Bumped on every change, to know when a count kept is stale.
    pub(crate) revision: u64,
    /// The selected rows the view matches, kept with the view's and
    /// the selection's versions it was counted at.
    counted: Option<(u64, u64, usize)>,
    /// What was worked out of the groups' rows for their boxes.
    pub(crate) groups: crate::group_checks::GroupCache,
}

impl GridState {
    /// Draws a column of boxes before the cells, or takes it away. A
    /// box ticks its row; the box in the header ticks or clears every
    /// row the view matches. The selection is kept either way.
    pub fn set_row_checkboxes(&mut self, shown: bool, cx: &mut Context<Self>) {
        self.row_checks.shown = shown;
        cx.notify();
    }

    /// Whether the column of boxes is drawn.
    pub fn row_checkboxes(&self) -> bool {
        self.row_checks.shown
    }

    /// The rows selected as rows, by ID. Sorting and filtering keep it;
    /// a row deleted leaves it.
    pub fn row_selection(&self) -> &RowSelection {
        &self.row_checks.rows
    }

    /// Replaces the rows selected as rows.
    pub fn set_row_selection(&mut self, rows: RowSelection, cx: &mut Context<Self>) {
        self.row_checks.rows = rows;
        self.row_checks.anchor = None;
        self.row_selection_changed(cx);
    }

    /// Whether the data row at a view row is selected as a row.
    pub fn is_row_selected(&mut self, row: usize) -> bool {
        self.row_id(row).is_some_and(|id| self.row_checks.rows.contains(id))
    }

    /// A press on a row's box: ticks or unticks it. With `run`, as
    /// with Shift held, every row from the one last ticked or
    /// unticked to this one takes that row's state instead. A group
    /// row, or one not loaded, has no box and is left be.
    pub fn toggle_row_selected(&mut self, row: usize, run: bool, cx: &mut Context<Self>) {
        let Some(id) = self.row_id(row) else { return };
        let from = match (run, self.row_checks.anchor) {
            (true, Some(anchor)) => self.row_position(anchor),
            _ => None,
        };
        match from {
            Some(from) => {
                let selected = self.row_checks.rows.contains(self.row_checks.anchor.unwrap_or(id));
                for at in from.min(row)..=from.max(row) {
                    if let Some(id) = self.row_id(at) {
                        self.row_checks.rows.set(id, selected);
                    }
                }
            }
            None => self.row_checks.rows.toggle(id),
        }
        self.row_checks.anchor = Some(id);
        self.row_selection_changed(cx);
    }

    /// Selects every row the view matches, without listing them.
    pub fn select_all_rows(&mut self, cx: &mut Context<Self>) {
        self.row_checks.rows.select_all();
        self.row_selection_changed(cx);
    }

    /// Selects no row.
    pub fn clear_row_selection(&mut self, cx: &mut Context<Self>) {
        self.row_checks.rows.clear();
        self.row_checks.anchor = None;
        self.row_selection_changed(cx);
    }

    /// A press on the header's box: clears every row when all are
    /// selected, and selects all otherwise.
    pub fn toggle_all_rows(&mut self, cx: &mut Context<Self>) {
        match self.all_rows_state() {
            CheckState::Checked => self.clear_row_selection(cx),
            _ => self.select_all_rows(cx),
        }
    }

    /// How many of the rows the view matches are selected as rows.
    /// Selecting all and then leaving rows out counts the rows matched
    /// less those left out, without reading any row.
    pub fn row_selection_count(&mut self) -> usize {
        let matched = self.matched_rows();
        match &self.row_checks.rows {
            RowSelection::AllExcept(_) => self.row_checks.rows.count(matched),
            RowSelection::Only(rows) if rows.is_empty() => 0,
            RowSelection::Only(rows) if self.paged.is_some() => rows.len().min(matched),
            RowSelection::Only(_) => {
                let version = self.shown_version();
                let revision = self.row_checks.revision;
                if let Some((at, of, count)) = self.row_checks.counted
                    && (at, of) == (version, revision)
                {
                    return count;
                }
                // Rows in closed groups count too.
                let result = match self.query.group_by.is_empty() {
                    true => self.result(),
                    false => self.all_open().unwrap_or_else(|| self.result()),
                };
                let rows = &self.row_checks.rows;
                let count = (result.rows.iter())
                    .filter(|row| matches!(row, ViewRow::Data { id, .. } if rows.contains(*id)))
                    .count();
                self.row_checks.counted = Some((version, revision, count));
                count
            }
        }
    }

    /// What the header's box shows: checked when every row the view
    /// matches is selected, mixed when some are, empty when none.
    pub fn all_rows_state(&mut self) -> CheckState {
        let (count, matched) = (self.row_selection_count(), self.matched_rows());
        match count {
            0 => CheckState::Empty,
            _ if count >= matched => CheckState::Checked,
            _ => CheckState::Mixed,
        }
    }

    /// How many data rows the view's filter and search keep.
    fn matched_rows(&mut self) -> usize {
        if let Some(paged) = &self.paged {
            return paged.rows.row_count();
        }
        self.result().matched
    }

    /// The rows selected as rows, in view order, among those laid out
    /// and loaded; `None` when none is selected, so actions fall back
    /// to the cells selected.
    pub(crate) fn checked_rows(&mut self) -> Option<Vec<RowId>> {
        if self.row_selection_count() == 0 {
            return None;
        }
        let count = self.row_count();
        let mut rows = Vec::new();
        for at in 0..count {
            if let Some(id) = self.row_id(at)
                && self.row_checks.rows.contains(id)
            {
                rows.push(id);
            }
        }
        Some(rows)
    }

    /// Lets go of rows no longer in the table. Rows left out of "all
    /// but these" stay left out.
    pub(crate) fn forget_gone_rows(&mut self) {
        if self.paged.is_some() {
            return;
        }
        if let RowSelection::Only(rows) = &mut self.row_checks.rows {
            let table = self.source.table();
            rows.retain(|id| table.row_of(*id).is_some());
        }
    }

    pub(crate) fn row_selection_changed(&mut self, cx: &mut Context<Self>) {
        self.row_checks.revision = self.row_checks.revision.wrapping_add(1);
        cx.notify();
    }
}
