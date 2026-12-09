// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A pivot of the grid's rows, over a table or asked of a paged source.

use grid_core::{RequestId, SourceError, ViewQuery};
use ui::Context;

use crate::pivot_table::PivotTable;
use crate::state::GridState;

/// What runs when a pivot is laid out, or cannot be.
pub(crate) type PivotDone = Box<dyn FnOnce(Result<PivotTable, String>, &mut Context<GridState>)>;

impl GridState {
    /// Lays out a pivot of the rows: `query`'s pivot, its filter and
    /// search over the grid's columns, as a [`PivotTable`] to show.
    /// Over a table `done` runs at once; over a paged source whose
    /// capabilities say `pivot`, when the source answers. A source that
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
        let Some(paged) = self.paged.as_deref_mut() else {
            let laid = PivotTable::new(self.table(), &query).map_err(|error| error.to_string());
            return done(laid, cx);
        };
        if let Some((id, _, older)) = paged.asks.pivot.take() {
            paged.rows.forget(id);
            older(Err("a newer pivot was asked".to_owned()), cx);
        }
        let Some(paged) = self.paged.as_deref_mut() else { return };
        match paged.rows.ask_pivot(query.clone()) {
            Ok(id) => paged.asks.pivot = Some((id, query, Box::new(done))),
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
        let Some((_, query, done)) = paged.asks.pivot.take_if(|(at, ..)| *at == id) else {
            return;
        };
        let schema = paged.rows.schema().to_vec();
        let laid = answer
            .and_then(|result| PivotTable::from_result(&schema, &query, *result))
            .map_err(|error| error.to_string());
        done(laid, cx);
    }
}
