// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A grid from rows of a Rust type, in one call.

use grid_core::{GridRow, RowError, Table};
use ui::Context;

use crate::state::GridState;

impl GridState {
    /// A grid over rows of a Rust type, its columns from the type
    /// (derive [`GridRow`] with `grid-derive`), those the type hides
    /// left out of view. No rows gives the columns and the empty
    /// state. Refused, with the row, when one breaks a limit.
    ///
    /// The grid keeps its own copy: read the rows back, edits and all,
    /// with [`Table::rows_as`] on [`table`](Self::table).
    pub fn from_rows<'a, R: GridRow + 'a>(
        rows: impl IntoIterator<Item = &'a R>,
        cx: &mut Context<Self>,
    ) -> Result<Self, RowError> {
        let table = Table::from_rows(rows)?;
        let mut state = Self::new(table, cx);
        for id in R::hidden() {
            let shown = state
                .table()
                .column_index(&id)
                .and_then(|index| state.columns.iter().position(|column| *column == index));
            if let Some(at) = shown {
                state.hide_column(at, cx);
            }
        }
        Ok(state)
    }
}
