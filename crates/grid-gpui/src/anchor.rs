// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Where the view is scrolled, by the first row and column it shows,
//! for a saved view to scroll back to.

use grid_core::{CellRef, ColumnId, RowId};
use grid_layout::{Axis, GridLayout, Pins, Viewport};

use crate::state::GridState;

impl GridState {
    /// The first row and column of the part of the view that scrolls,
    /// by ID: the one asked for when the next frame is to scroll there,
    /// otherwise as last drawn; `None` before a frame, or on a row with
    /// no ID, such as a group's.
    pub(crate) fn scroll_anchor(&mut self) -> Option<CellRef> {
        if let Some((row, column)) = &self.anchor {
            return Some(CellRef { row: *row, column: column.clone() });
        }
        let (row, column) = self.seen_first?;
        let column = self.spec(column)?.id.clone();
        Some(CellRef { row: self.row_id(row)?, column })
    }

    /// Asks the next frame to scroll the row and column with these IDs
    /// to the start of the part of the view that scrolls.
    pub(crate) fn scroll_to_anchor(&mut self, anchor: Option<(RowId, ColumnId)>) {
        self.anchor = anchor;
    }
}

/// Notes what a frame shows first, and scrolls to an anchor asked for:
/// its row and column, found now, at the start of the scrolling part.
/// One not found leaves that axis as it is.
pub(crate) fn follow(state: &mut GridState, layout: &GridLayout, viewport: &mut Viewport) {
    scroll_to(state, layout, viewport);
    let first = |bands: [grid_layout::Band; 3]| bands[1].indices.start;
    let (rows, columns) = (layout.visible_rows(viewport), layout.visible_columns(viewport));
    state.seen_first = Some((first(rows), first(columns)));
}

/// Scrolls to the anchor asked for, if any.
fn scroll_to(state: &mut GridState, layout: &GridLayout, viewport: &mut Viewport) {
    let Some((row, column)) = state.anchor.take() else { return };
    let (most_x, most_y) = layout.max_scroll(viewport);
    let start = |axis: &Axis, pins: Pins, at: usize| {
        axis.offset(at) - axis.offset(pins.leading.min(axis.count()))
    };
    if let Some(at) = state.row_position(row) {
        viewport.scroll_y = start(&layout.rows, layout.row_pins, at).clamp(0.0, most_y);
    }
    let shown = state
        .columns
        .iter()
        .position(|index| state.table().specs().get(*index).is_some_and(|spec| spec.id == column));
    if let Some(at) = shown {
        viewport.scroll_x = start(&layout.columns, layout.column_pins, at).clamp(0.0, most_x);
    }
    state.scroll = (viewport.scroll_x, viewport.scroll_y);
}
