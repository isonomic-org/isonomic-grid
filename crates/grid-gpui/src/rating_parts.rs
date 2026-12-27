// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A rating's stars under the pointer: over a star of a cell that
//! takes edits the pointer is the pointing hand and the stars fill up
//! to it; a press sets the rating to it, or to none when it is the
//! rating already, as one step of undo. A read-only rating keeps the
//! arrow.

use grid_interact::Cell;
use ui::{Context, Pixels, Point, Window, px};

use crate::element::PADDING_REMS;
use crate::painters::Painter;
use crate::rich_art::star_bounds;
use crate::view::GridView;

impl GridView {
    /// The star of a rating cell under the pointer, from 1; `None` off
    /// every star, or for a cell that does not take edits.
    pub(crate) fn star_at(
        &self,
        row: usize,
        column: usize,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<u32> {
        let max = self.state.update(cx, |state, _| {
            let rating = state.painter(column) == Painter::Rating && !state.is_group(row);
            let editable = rating && state.is_cell_editable(row, column);
            editable.then(|| state.spec(column).map(grid_formats::rating_max)).flatten()
        })?;
        let cell = self.cell_bounds(row, column)?;
        let line = window.line_height();
        let padding = window.rem_size() * PADDING_REMS;
        let top = cell.origin.y + ((cell.size.height - line) / 2.).max(px(0.));
        let left = cell.origin.x + padding;
        (0..max).find(|n| star_bounds(left, top, line, *n).contains(&at)).map(|n| n + 1)
    }

    /// A press on a rating's star: sets the rating to it, or to none
    /// when the rating is that already. Says whether it was one.
    pub(crate) fn press_star(&mut self, row: usize, column: usize, cx: &mut Context<Self>) -> bool {
        let Some((cell, star)) = self.over_star else { return false };
        if cell != (Cell { row, column }) {
            return false;
        }
        self.state.update(cx, |state, cx| {
            state.click(cell, false, false, cx);
            let value = state.cell_value(row, column).unwrap_or(grid_core::Value::Null);
            let now = state.spec(column).and_then(|spec| grid_formats::stars(&value, spec));
            let to = if now == Some(star) { 0 } else { star };
            _ = state.set_cell_text(row, column, &to.to_string(), cx);
        });
        true
    }
}
