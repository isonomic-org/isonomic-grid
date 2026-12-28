// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A group row's box over a paged source. The rows a group holds are
//! not all loaded, open or closed, so they are asked of the source
//! (`PagedRows::gather_group`), one group at a time, and kept by the
//! group's path until the query or the rows change. Until a group's
//! rows are in, its box shows what is known without them: empty when
//! no row is selected, checked when every row is, and empty
//! otherwise; a press waits for them and then ticks or clears them all.

use std::collections::HashMap;

use grid_core::{RequestId, RowId, SourceError, Value};
use grid_interact::RowSelection;
use grid_query::PagedRow;
use ui::Context;

use crate::row_checks::CheckState;
use crate::state::{GridEvent, GridState};

/// The rows of a paged view's groups, asked of the source.
#[derive(Default)]
pub(crate) struct GroupRows {
    /// The query the rows were asked under, without which groups are
    /// open: a new one forgets them.
    query: String,
    /// Each group's rows, by its path written out.
    known: HashMap<String, Vec<RowId>>,
    /// The group asked for and not answered: its request, its path,
    /// and whether a press on its box waits for it.
    asking: Option<(RequestId, Vec<Value>, bool)>,
}

/// A group's path as a key: values written out, so a not-a-number
/// key finds itself.
fn key(path: &[Value]) -> String {
    format!("{path:?}")
}

impl GridState {
    /// The query a paged view's group rows were asked under.
    fn group_rows_query(&self) -> String {
        let query = grid_core::ViewQuery { expanded: Default::default(), ..self.query.clone() };
        format!("{query:?}")
    }

    /// Forgets the groups' rows asked under another query.
    fn fresh_group_rows(&mut self) {
        let query = self.group_rows_query();
        let Some(paged) = self.paged.as_deref_mut() else { return };
        if paged.group_rows.query != query {
            if let Some((id, ..)) = paged.group_rows.asking.take() {
                paged.rows.forget(id);
            }
            paged.group_rows = GroupRows { query, ..GroupRows::default() };
        }
    }

    /// Forgets every group's rows, as when rows were edited, added or
    /// deleted, here or elsewhere: a row may have moved between groups.
    pub(crate) fn forget_group_rows(&mut self) {
        if let Some(paged) = self.paged.as_deref_mut() {
            paged.group_rows.known.clear();
        }
    }

    /// The rows a paged view's group holds, if they are in.
    pub(crate) fn paged_group_ids(&mut self, row: usize) -> Option<Vec<RowId>> {
        self.fresh_group_rows();
        let paged = self.paged.as_deref()?;
        let group = paged.rows.group(row)?;
        paged.group_rows.known.get(&key(&group.path)).cloned()
    }

    /// What a paged view's group row's box shows; asks for the group's
    /// rows when it cannot tell without them.
    pub(crate) fn paged_group_state(&mut self, row: usize) -> Option<CheckState> {
        if let Some(ids) = self.paged_group_ids(row) {
            return Some(self.state_of(&ids));
        }
        let ruled = self.row_checks.selectable.is_some();
        match &self.row_checks.rows {
            RowSelection::Only(rows) if rows.is_empty() => return Some(CheckState::Empty),
            RowSelection::AllExcept(rows) if rows.is_empty() && !ruled => {
                return Some(CheckState::Checked);
            }
            _ => {}
        }
        // A group too big to ask for shows empty; a press says why.
        drop(self.ask_group_rows(row, false));
        Some(CheckState::Empty)
    }

    /// A press on a paged view's group row's box: ticks or clears the
    /// group's rows now when they are in, or once they arrive.
    pub(crate) fn toggle_paged_group(&mut self, row: usize, cx: &mut Context<Self>) {
        match self.paged_group_ids(row) {
            Some(ids) => self.toggle_ids(&ids, cx),
            None => {
                if let Err(error) = self.ask_group_rows(row, true) {
                    let why = format!("could not select the group's rows: {error}");
                    cx.emit(GridEvent::Refused(why));
                }
            }
        }
    }

    /// Asks the source for a group's rows, unless another group's are
    /// being asked for; a press waits on the group asked for.
    fn ask_group_rows(&mut self, row: usize, pressed: bool) -> Result<(), SourceError> {
        let Some(paged) = self.paged.as_deref_mut() else { return Ok(()) };
        let Some(group) = paged.rows.group(row) else { return Ok(()) };
        match &mut paged.group_rows.asking {
            Some((_, path, waits)) if Value::same_path(path, &group.path) => {
                *waits |= pressed;
                return Ok(());
            }
            // A press takes the place of a box being drawn.
            Some((id, _, false)) if pressed => {
                let id = *id;
                paged.rows.forget(id);
                paged.group_rows.asking = None;
            }
            Some(_) => return Ok(()),
            None => {}
        }
        let id = paged.rows.gather_group(&group)?;
        paged.group_rows.asking = Some((id, group.path, pressed));
        Ok(())
    }

    /// Takes in a group's rows if `id` asked for them, and gives back
    /// an answer that is for something else.
    pub(crate) fn group_rows_in(
        &mut self,
        id: RequestId,
        rows: Result<Vec<PagedRow>, SourceError>,
        cx: &mut Context<Self>,
    ) -> Option<Result<Vec<PagedRow>, SourceError>> {
        let paged = self.paged.as_deref_mut()?;
        let Some((_, path, pressed)) = paged.group_rows.asking.take_if(|(at, ..)| *at == id) else {
            return Some(rows);
        };
        let ids: Vec<RowId> = match rows {
            Ok(rows) => rows.iter().map(|row| row.id).collect(),
            Err(error) => {
                if pressed {
                    let why = format!("could not select the group's rows: {error}");
                    cx.emit(GridEvent::Refused(why));
                }
                return None;
            }
        };
        paged.group_rows.known.insert(key(&path), ids.clone());
        if pressed {
            self.toggle_ids(&ids, cx);
        }
        cx.notify();
        None
    }

    /// How many of these rows that can be selected are.
    fn state_of(&self, ids: &[RowId]) -> CheckState {
        let ids: Vec<RowId> =
            ids.iter().copied().filter(|id| self.is_row_selectable(*id)).collect();
        let selected = ids.iter().filter(|id| self.row_checks.rows.contains(**id)).count();
        match selected {
            0 => CheckState::Empty,
            n if n == ids.len() => CheckState::Checked,
            _ => CheckState::Mixed,
        }
    }

    /// Selects every one of these rows that can be, or clears them when
    /// all are selected.
    fn toggle_ids(&mut self, ids: &[RowId], cx: &mut Context<Self>) {
        let selected = self.state_of(ids) != CheckState::Checked;
        for id in ids {
            if self.is_row_selectable(*id) {
                self.row_checks.rows.set(*id, selected);
            }
        }
        self.row_checks.anchor = None;
        self.row_selection_changed(cx);
    }
}
