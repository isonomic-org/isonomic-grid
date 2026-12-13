// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which lines the grid draws between its cells, and borders a host
//! puts on cells by rule. Lines are drawn over the cells' backgrounds
//! and under the active cell's outline, in the theme's line color; a
//! group row's line in its own color when the theme sets one.

use std::rc::Rc;

use grid_core::{ColumnId, RowId};
use ui::{Bounds, Pixels};

use crate::state::GridState;
use crate::view::GridView;

/// The lines drawn between cells. By default a line under each row and
/// none between columns; the header's bottom line and the line along a
/// pinned band's inner edge are always drawn.
///
/// ```
/// use grid_gpui::GridLines;
///
/// let lines = GridLines::new(true, true);
/// assert!(lines.horizontal && lines.vertical);
/// assert_eq!(GridLines::default(), GridLines::new(true, false));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct GridLines {
    /// A line under each row.
    pub horizontal: bool,
    /// A line at the right of each column.
    pub vertical: bool,
}

impl Default for GridLines {
    fn default() -> Self {
        Self { horizontal: true, vertical: false }
    }
}

impl GridLines {
    /// Lines under rows, between columns, both or neither.
    pub fn new(horizontal: bool, vertical: bool) -> Self {
        Self { horizontal, vertical }
    }
}

/// The sides of a cell a border is drawn on.
///
/// ```
/// use grid_gpui::CellBorders;
///
/// let boxed = CellBorders::all();
/// assert!(boxed.top && boxed.bottom && boxed.left && boxed.right);
/// assert!(CellBorders::default().is_empty());
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct CellBorders {
    /// Along the cell's top.
    pub top: bool,
    /// Along the cell's bottom.
    pub bottom: bool,
    /// Along the cell's left side.
    pub left: bool,
    /// Along the cell's right side.
    pub right: bool,
}

impl CellBorders {
    /// Borders on the sides given.
    pub fn new(top: bool, bottom: bool, left: bool, right: bool) -> Self {
        Self { top, bottom, left, right }
    }

    /// A border on every side.
    pub fn all() -> Self {
        Self::new(true, true, true, true)
    }

    /// No border.
    pub fn is_empty(&self) -> bool {
        !(self.top || self.bottom || self.left || self.right)
    }
}

/// The host's rule for a cell's borders, by row ID and column ID.
pub(crate) type BorderFn = Rc<dyn Fn(RowId, &ColumnId) -> CellBorders>;

/// A line one whole number of device pixels thick, the fewest that is
/// at least one: at a scale of 1.5, one device pixel, not one and a half.
pub(crate) fn hairline(scale: f32) -> f32 {
    let scale = if scale.is_finite() && scale > 0.0 { scale } else { 1.0 };
    scale.floor().max(1.0) / scale
}

/// A line under each row in view, kept out from under pinned rows:
/// those of data rows when `horizontal`, and those of group rows, apart.
/// `span` is the top and bottom of the scrolling rows, how far a line
/// runs, and its thickness.
pub(crate) fn row_lines(
    rows: &[(usize, f32, f32, bool)],
    groups: &[bool],
    (top, bottom, across, hairline): (f32, f32, f32, f32),
    horizontal: bool,
    at: impl Fn(f32, f32, f32, f32) -> Bounds<Pixels>,
) -> (Vec<Bounds<Pixels>>, Vec<Bounds<Pixels>>) {
    let (mut lines, mut group_lines) = (Vec::new(), Vec::new());
    for ((_, y, height, pinned), group) in rows.iter().zip(groups) {
        let line = y + height - hairline;
        if !(*pinned || (line >= top && line < bottom)) {
            continue;
        }
        // A group row has its line whatever the lines between rows.
        match *group {
            true => group_lines.push(at(0.0, line, across, hairline)),
            false if horizontal => lines.push(at(0.0, line, across, hairline)),
            false => {}
        }
    }
    (lines, group_lines)
}

/// A line at the right of each column in view, one per column: those
/// of scrolling columns only where they show between the pinned
/// columns (`span`, from the cells' left).
pub(crate) fn vertical(
    columns: &[(usize, f32, f32, bool)],
    span: (f32, f32),
    (hairline, down): (f32, f32),
    at: impl Fn(f32, f32, f32, f32) -> Bounds<Pixels>,
) -> Vec<Bounds<Pixels>> {
    let mut rules = Vec::with_capacity(columns.len());
    for (_, x, width, pinned) in columns {
        let line = (x + width - hairline).max(*x);
        if *pinned || (line >= span.0 && line < span.1) {
            rules.push(at(line, 0.0, hairline, down));
        }
    }
    rules
}

/// The borders a host's rule puts on the data cells in view, each
/// with the part of the grid it shows in, so that a scrolling cell's
/// border does not show over pinned cells.
pub(crate) fn borders(
    state: &mut GridState,
    rule: &BorderFn,
    cells: &[(usize, usize, Bounds<Pixels>, Bounds<Pixels>)],
    hairline: Pixels,
) -> Vec<(Bounds<Pixels>, Bounds<Pixels>)> {
    let mut out = Vec::new();
    for (row, column, bounds, within) in cells {
        let Some(id) = state.row_id(*row) else { continue };
        let Some(spec) = state.spec(*column).map(|spec| spec.id.clone()) else { continue };
        let sides = rule(id, &spec);
        let (o, s) = (bounds.origin, bounds.size);
        let edge = |x, y, w, h| Bounds::new(ui::point(x, y), ui::size(w, h));
        if sides.top {
            out.push((edge(o.x, o.y, s.width, hairline), *within));
        }
        if sides.bottom {
            out.push((edge(o.x, o.y + s.height - hairline, s.width, hairline), *within));
        }
        if sides.left {
            out.push((edge(o.x, o.y, hairline, s.height), *within));
        }
        if sides.right {
            out.push((edge(o.x + s.width - hairline, o.y, hairline, s.height), *within));
        }
    }
    out
}

impl GridView {
    /// Sets which lines the grid draws between its cells.
    pub fn set_grid_lines(&mut self, lines: GridLines, cx: &mut ui::Context<Self>) {
        self.lines = lines;
        cx.notify();
    }

    /// The lines the grid draws between its cells.
    pub fn grid_lines(&self) -> GridLines {
        self.lines
    }

    /// Borders on cells, by a rule over each data cell in view, given
    /// its row ID and column ID. Drawn in the theme's line color over
    /// the cell's background, so a border follows its row through a
    /// sort or a filter.
    pub fn set_cell_borders(
        &mut self,
        rule: impl Fn(RowId, &ColumnId) -> CellBorders + 'static,
        cx: &mut ui::Context<Self>,
    ) {
        self.borders = Some(Rc::new(rule));
        cx.notify();
    }

    /// Takes the borders a rule put on cells away.
    pub fn clear_cell_borders(&mut self, cx: &mut ui::Context<Self>) {
        self.borders = None;
        cx.notify();
    }

    /// The lines the last frame drew between cells and along pinned
    /// bands, borders and group rows' lines included, in the window.
    #[doc(hidden)]
    pub fn drawn_lines(&self) -> Vec<Bounds<Pixels>> {
        let frame = self.frame.borrow();
        let borders = frame.borders.iter().map(|(at, _)| *at);
        frame.rules.iter().chain(&frame.group_rules).copied().chain(borders).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::hairline;

    #[test]
    fn a_hairline_is_whole_device_pixels() {
        assert_eq!(hairline(1.0), 1.0);
        assert_eq!(hairline(2.0), 1.0);
        assert!((hairline(1.5) * 1.5 - 1.0).abs() < 1e-6, "one device pixel at 1.5");
        assert!((hairline(2.5) * 2.5 - 2.0).abs() < 1e-6);
        assert_eq!(hairline(0.0), 1.0);
        assert_eq!(hairline(f32::NAN), 1.0);
    }
}
