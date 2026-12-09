// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Yes-or-no cells drawn as a box, checked or not. Space flips the
//! active one; a press on its box flips it too. Either is one step of
//! undo, like any edit.

use grid_core::{ColumnType, Value};
use ui::{Bounds, Pixels, Point, point, px, size};

use crate::state::GridState;

/// The mark drawn in a checked box. An unchecked box, and an empty
/// cell, draw none.
pub(crate) fn mark(check: Option<bool>) -> String {
    if check == Some(true) { "✓".to_owned() } else { String::new() }
}

/// Where a yes-or-no cell's box is drawn: a square as tall as a line
/// of text, at the cell's padding from its left, in its middle.
pub(crate) fn check_box(cell: Bounds<Pixels>, padding: Pixels, line: Pixels) -> Bounds<Pixels> {
    let top = ((cell.size.height - line) / 2.).max(px(0.));
    Bounds::new(cell.origin + point(padding, top), size(line, line))
}

/// Whether a point lies on a yes-or-no cell's box.
pub(crate) fn on_box(
    cell: Bounds<Pixels>,
    padding: Pixels,
    line: Pixels,
    at: Point<Pixels>,
) -> bool {
    check_box(cell, padding, line).contains(&at)
}

impl GridState {
    /// Whether a visible column's cells are drawn as boxes.
    pub(crate) fn is_check(&self, column: usize) -> bool {
        self.spec(column).is_some_and(|spec| spec.ty == ColumnType::Bool)
    }

    /// Whether a cell holds yes.
    pub(crate) fn is_checked(&mut self, row: usize, column: usize) -> bool {
        matches!(self.cell_value(row, column), Some(Value::Bool(true)))
    }
}

impl crate::view::GridView {
    /// Whether a point lies on the box of a cell as last drawn.
    pub(crate) fn on_check_box(
        &self,
        row: usize,
        column: usize,
        at: Point<Pixels>,
        window: &ui::Window,
    ) -> bool {
        let Some(cell) = self.cell_bounds(row, column) else { return false };
        let padding = window.rem_size() * crate::element::PADDING_REMS;
        on_box(cell, padding, window.line_height(), at)
    }
}
