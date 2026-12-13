// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A group row's box in the column of row boxes: it stands for every
//! data row the group holds, open or closed, and shows checked when
//! all are selected, mixed when some are, empty when none. Over a
//! paged source a group's rows are not all known, so its box is not
//! drawn.

use std::collections::HashMap;
use std::rc::Rc;

use grid_core::{Expansion, RowId};
use grid_query::{ViewResult, ViewRow};
use ui::Context;

use crate::row_checks::CheckState;
use crate::state::GridState;

/// The view with every group open, and the groups' states worked out
/// from it, kept while the view and the selection stay as they were.
#[derive(Clone, Debug, Default)]
pub(crate) struct GroupCache {
    at: (u64, u64),
    open: Option<Rc<ViewResult>>,
    states: HashMap<usize, CheckState>,
}

impl GridState {
    /// The data rows a group row holds, open or closed, by ID; `None`
    /// for a row that is not a group row or a paged grid's.
    pub fn group_row_ids(&mut self, row: usize) -> Option<Vec<RowId>> {
        if self.paged.is_some() {
            return None;
        }
        let result = self.result();
        let Some(ViewRow::Group { path, depth, .. }) = result.rows.get(row) else { return None };
        let (path, depth) = (path.clone(), *depth);
        let open = self.all_open()?;
        let start = open.rows.iter().position(|at| {
            matches!(at, ViewRow::Group { path: other, depth: d, .. }
                if *d == depth && grid_core::Value::same_path(other, &path))
        })?;
        let mut ids = Vec::new();
        for at in &open.rows[start + 1..] {
            match at {
                ViewRow::Data { id, .. } => ids.push(*id),
                ViewRow::Group { depth: d, .. } if *d <= depth => break,
                _ => {}
            }
        }
        Some(ids)
    }

    /// What a group row's box shows; `None` for a row that is not one
    /// or a paged grid's.
    pub fn group_check_state(&mut self, row: usize) -> Option<CheckState> {
        if self.paged.is_some() || !self.is_group(row) {
            return None;
        }
        self.fresh_group_cache();
        if let Some(state) = self.row_checks.groups.states.get(&row) {
            return Some(*state);
        }
        let ids = self.group_row_ids(row)?;
        let ids: Vec<RowId> = ids.into_iter().filter(|id| self.is_row_selectable(*id)).collect();
        let selected = ids.iter().filter(|id| self.row_checks.rows.contains(**id)).count();
        let state = match selected {
            0 => CheckState::Empty,
            n if n == ids.len() => CheckState::Checked,
            _ => CheckState::Mixed,
        };
        self.row_checks.groups.states.insert(row, state);
        Some(state)
    }

    /// A press on a group row's box: selects every row it holds, or
    /// clears them when all are selected.
    pub fn toggle_group_selected(&mut self, row: usize, cx: &mut Context<Self>) {
        let Some(state) = self.group_check_state(row) else { return };
        let Some(ids) = self.group_row_ids(row) else { return };
        let selected = state != CheckState::Checked;
        for id in ids {
            if self.is_row_selectable(id) {
                self.row_checks.rows.set(id, selected);
            }
        }
        self.row_checks.anchor = None;
        self.row_selection_changed(cx);
    }

    /// The view with every group open: the view itself when it already
    /// is, or the query run again with them open, once per view.
    pub(crate) fn all_open(&mut self) -> Option<Rc<ViewResult>> {
        self.fresh_group_cache();
        if let Some(open) = &self.row_checks.groups.open {
            return Some(open.clone());
        }
        let open = match self.query.expanded {
            Expansion::All => self.result(),
            _ => {
                let mut query = self.query.clone();
                query.expanded = Expansion::All;
                Rc::new(grid_query::execute(self.table(), &query).ok()?)
            }
        };
        self.row_checks.groups.open = Some(open.clone());
        Some(open)
    }

    /// Forgets what was worked out of the groups when the view or the
    /// selection changed since.
    fn fresh_group_cache(&mut self) {
        let at = (self.shown_version(), self.row_checks.revision);
        if self.row_checks.groups.at != at {
            let open =
                self.row_checks.groups.open.take().filter(|_| at.0 == self.row_checks.groups.at.0);
            self.row_checks.groups = GroupCache { at, open, states: HashMap::new() };
        }
    }
}
