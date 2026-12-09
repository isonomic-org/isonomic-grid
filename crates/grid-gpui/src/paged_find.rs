// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Find over a paged grid. A source that finds is asked for the next
//! match over every row of the query, loaded or not, and the active
//! cell goes to it when the answer comes; the view then scrolls there
//! and the row is fetched. Over a source that does not find, the rows
//! loaded are looked through and the find bar says so.

use grid_core::{FindMatch, FindReply, FindRequest, FindStep, RequestId, SourceError, fold};
use grid_interact::Cell;
use grid_query::{Found, value_holds};
use ui::Context;

use crate::state::{GridEvent, GridState};

/// What a find over a paged grid last came to, for the find bar.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct PagedFound {
    /// Where the match moved to lies among the matches, from one.
    pub(crate) place: Option<usize>,
    /// How many cells hold the text, and whether there may be more.
    pub(crate) total: (usize, bool),
    /// Only the loaded rows were looked through.
    pub(crate) loaded_only: bool,
    /// The cell to bring into view, once.
    pub(crate) reveal: Option<Cell>,
    /// Not yet read by the find bar.
    pub(crate) fresh: bool,
    /// Why the source was not asked, or could not answer.
    pub(crate) refused: Option<String>,
}

impl GridState {
    /// Finds over a paged grid: asks the source when it finds, and
    /// gives `None`, the answer moving the active cell later; else
    /// looks through the loaded rows at once. `moves` is false for a
    /// count only.
    pub(crate) fn find_paged(
        &mut self,
        text: &str,
        step: FindStep,
        moves: bool,
    ) -> Option<(Cell, usize, usize)> {
        let at = self.selection.active;
        let from = moves.then_some((at.row, at.column));
        let request = FindRequest {
            query: self.query.clone(),
            columns: self.shown_ids(),
            needle: text.to_owned(),
            from,
            step,
        };
        let paged = self.paged.as_deref_mut()?;
        if let Some((id, ..)) = paged.asks.find.take() {
            paged.rows.forget(id);
        }
        match paged.rows.ask_find(request.clone()) {
            Ok(id) => {
                paged.asks.find = Some((id, request, moves));
                None
            }
            Err(SourceError::Unsupported(_)) => self.find_loaded(&request, moves),
            Err(error) => {
                // Said in the find bar, and to the host when it moves.
                let refused = Some(error.to_string());
                paged.asks.found = Some(PagedFound { fresh: true, refused, ..Default::default() });
                if moves {
                    paged.asks.refusal = Some(format!("could not find: {error}"));
                }
                None
            }
        }
    }

    /// Says why a find was refused before the source was asked, once.
    pub(crate) fn take_find_refusal(&mut self) -> Option<String> {
        self.paged.as_deref_mut()?.asks.refusal.take()
    }

    /// Drops a find that waits for the source: its answer no longer
    /// moves the active cell.
    pub(crate) fn forget_find(&mut self) {
        if let Some(paged) = self.paged.as_deref_mut()
            && let Some((id, ..)) = paged.asks.find.take()
        {
            paged.rows.forget(id);
        }
    }

    /// Whether a find waits for the source's answer.
    pub(crate) fn find_waiting(&self) -> bool {
        self.paged.as_deref().is_some_and(|paged| paged.asks.find.is_some())
    }

    /// What the last find over a paged grid came to, once.
    pub(crate) fn take_paged_found(&mut self) -> Option<PagedFound> {
        let found = self.paged.as_deref_mut()?.asks.found.as_mut()?;
        if !found.fresh {
            return None;
        }
        found.fresh = false;
        let taken = found.clone();
        found.reveal = None;
        Some(taken)
    }

    /// The source's answer to a find.
    pub(crate) fn found_paged(
        &mut self,
        id: RequestId,
        reply: Result<FindReply, SourceError>,
        cx: &mut Context<Self>,
    ) {
        let Some(paged) = self.paged.as_deref_mut() else { return };
        let Some((_, request, moves)) = paged.asks.find.take_if(|(at, ..)| *at == id) else {
            return;
        };
        let reply = match reply {
            Ok(reply) if request.query.same_as(&self.query) => reply,
            Ok(_) => return,
            Err(error) => {
                let refused = Some(error.to_string());
                paged.asks.found = Some(PagedFound { fresh: true, refused, ..Default::default() });
                cx.notify();
                return self.refuse(format!("could not find: {error}"), cx);
            }
        };
        let total = reply.total.map_or((reply.ordinal.unwrap_or(0), true), |total| (total, false));
        let mut found = PagedFound { total, fresh: true, ..PagedFound::default() };
        if let (true, Some(hit)) = (moves, &reply.hit) {
            // A match past the rows known says there are rows up to it.
            let known = hit.row < self.row_count()
                || self.paged.as_deref_mut().is_some_and(|paged| paged.rows.know_rows(hit.row + 1));
            if !known {
                paged_found(self, found);
                return self.refuse("the match lies past the rows known so far".to_owned(), cx);
            }
            // The match's column by its ID: columns may have been moved
            // or hidden since the find was asked. One no longer shown
            // keeps the active column.
            let specs = self.table().specs();
            let shown = (self.columns.iter())
                .position(|at| specs.get(*at).is_some_and(|spec| spec.id == hit.column));
            let column = shown.unwrap_or(self.selection.active.column);
            let cell = Cell { row: hit.row, column };
            self.select_row_cell(cell, hit.id);
            found.place = reply.ordinal;
            found.reveal = Some(cell);
            cx.emit(GridEvent::SelectionChanged);
        }
        paged_found(self, found);
        cx.notify();
    }

    /// Looks through the loaded rows, as find over a table looks
    /// through all of them.
    fn find_loaded(&mut self, request: &FindRequest, moves: bool) -> Option<(Cell, usize, usize)> {
        let needle = fold(request.needle.trim());
        let paged = self.paged.as_deref()?;
        let specs: Vec<_> = self
            .columns
            .iter()
            .filter_map(|index| Some((*index, self.table().specs().get(*index)?)))
            .collect();
        let mut found = Found::default();
        for row in paged.rows.loaded_positions() {
            let Some(loaded) = paged.rows.row(row) else { continue };
            for (column_at, (index, spec)) in specs.iter().enumerate() {
                let value = loaded.values.get(*index);
                if value.is_some_and(|value| value_holds(value, spec, &needle)) {
                    let column = spec.id.clone();
                    found.matches.push(FindMatch { id: loaded.id, column, row, column_at });
                }
            }
        }
        let total = found.matches.len();
        let mut result = PagedFound {
            total: (total, false),
            loaded_only: true,
            fresh: true,
            ..PagedFound::default()
        };
        let hit = match request.step {
            _ if !moves => None,
            FindStep::Next => found.next(request.from),
            FindStep::Previous => found.previous(request.from),
            FindStep::Here => {
                let at = request.from.unwrap_or_default();
                let here = found.matches.partition_point(|m| (m.row, m.column_at) < at);
                found.matches.get(here).or_else(|| found.matches.first())
            }
        }
        .cloned();
        let Some(hit) = hit else {
            paged_found(self, result);
            return None;
        };
        let cell = Cell { row: hit.row, column: hit.column_at };
        let place = found.ordinal(hit.id, &hit.column).unwrap_or(0);
        self.select_row_cell(cell, hit.id);
        result.place = Some(place);
        paged_found(self, result);
        Some((cell, place, total))
    }
}

fn paged_found(state: &mut GridState, found: PagedFound) {
    if let Some(paged) = state.paged.as_deref_mut() {
        paged.asks.found = Some(found);
    }
}
