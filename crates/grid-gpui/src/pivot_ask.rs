// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A pivot of the grid's rows, over a table or asked of a paged source.

use grid_core::{RequestId, SourceError, ViewQuery};
use ui::Context;

use crate::pivot_table::PivotTable;
use crate::state::GridState;

/// What runs when a pivot is laid out, or cannot be.
pub(crate) type PivotDone = Box<dyn FnOnce(Result<PivotTable, String>, &mut Context<GridState>)>;

/// A pivot asked of a paged source: the request, the host's query, what
/// runs when it is in, and whether every row group was asked for.
pub(crate) type PivotAsk = (RequestId, ViewQuery, PivotDone, bool);

impl GridState {
    /// Lays out a pivot of the rows: `query`'s pivot, its filter and
    /// search over the grid's columns, as a [`PivotTable`] to show.
    /// Over a table `done` runs at once, or once the pivot is laid out
    /// in the background over a big one ([`GridState::is_computing`]),
    /// laid out again if the table is edited meanwhile; over a paged source whose
    /// capabilities say `pivot`, when the source answers. Every row
    /// group is asked for, so a grid of it can open each, and only
    /// those the query's expansion shows when every one would pass
    /// [`grid_core::MAX_PIVOT_CELLS`]. A source that
    /// does not pivot, a query with no pivot and the pivot's own
    /// refusals give `done` the reason, as does an answer of another
    /// shape than asked. A newer pivot takes the place of one that
    /// waits, which gets an error.
    pub fn pivot_table_with(
        &mut self,
        query: ViewQuery,
        cx: &mut Context<Self>,
        done: impl FnOnce(Result<PivotTable, String>, &mut Context<Self>) + 'static,
    ) {
        if self.is_big() {
            return self.pivot_in_background(query, Box::new(done), cx);
        }
        self.drop_waiting_pivot(cx);
        let Some(paged) = self.paged.as_deref_mut() else {
            let laid = PivotTable::new(self.table(), &query).map_err(|error| error.to_string());
            return done(laid, cx);
        };
        if let Some((id, _, older, _)) = paged.asks.pivot.take() {
            paged.rows.forget(id);
            older(Err("a newer pivot was asked".to_owned()), cx);
        }
        self.ask_pivot(query, Box::new(done), true, cx);
    }

    /// Asks the source for a pivot, of every row group or as `query`'s
    /// expansion shows.
    fn ask_pivot(
        &mut self,
        query: ViewQuery,
        done: PivotDone,
        every: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(paged) = self.paged.as_deref_mut() else { return };
        let asked = if every { crate::every_row(&query) } else { query.clone() };
        match paged.rows.ask_pivot(asked) {
            Ok(id) => paged.asks.pivot = Some((id, query, done, every)),
            Err(error) => done(Err(error.to_string()), cx),
        }
    }

    /// The source's answer to a pivot.
    pub(crate) fn pivoted(
        &mut self,
        id: RequestId,
        answer: Result<Box<grid_core::PivotResult>, SourceError>,
        cx: &mut Context<Self>,
    ) {
        let Some(paged) = self.paged.as_deref_mut() else { return };
        let Some((_, query, done, every)) = paged.asks.pivot.take_if(|(at, ..)| *at == id) else {
            return;
        };
        if every
            && query.expanded != grid_core::Expansion::All
            && matches!(answer, Err(SourceError::Limit("pivot cells")))
        {
            return self.ask_pivot(query, done, false, cx);
        }
        let Some(paged) = self.paged.as_deref_mut() else { return };
        let schema = paged.rows.schema().to_vec();
        let laid = answer
            .and_then(|result| PivotTable::from_result(&schema, &query, *result))
            .map_err(|error| error.to_string());
        done(laid, cx);
    }
}
