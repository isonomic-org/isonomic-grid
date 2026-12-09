// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The fill handle: a small square on the corner of the selection.
//! Dragging it down, up, left or right outlines the cells a fill would
//! reach, and letting go fills them, each line continuing its own
//! series, as one step of undo (see [`GridState::fill_to`]). A
//! read-only table ([`GridState::is_read_only`]) has no handle.

use grid_interact::Cell;
use grid_layout::Hit;
use ui::component::ActiveTheme as _;
use ui::{
    Bounds, Context, CursorStyle, InteractiveElement as _, IntoElement, MouseButton,
    MouseDownEvent, Pixels, Point, Styled as _, div, px,
};

use crate::GridState;
use crate::pointer::Drag;
use crate::view::GridView;

impl GridView {
    /// Where the handle sits, from the grid's top left: on the bottom
    /// right corner of the last selected range, while that corner is on
    /// screen, no cell is being edited and the table takes edits.
    fn handle_at(&self, cx: &mut Context<Self>) -> Option<Point<Pixels>> {
        let state = self.state.read(cx);
        if state.editing().is_some() || state.is_read_only() {
            return None;
        }
        let range = state.selection().ranges.last().copied()?;
        let corner = Cell { row: range.rows().1, column: range.columns().1 };
        let bounds = self.cell_bounds(corner.row, corner.column)?;
        let (grid, cells) = (self.bounds(), self.cell_area()?);
        let at = bounds.bottom_right();
        // A corner past the cells drawn, or on their top or left edge
        // where its cell is out of sight, is not offered; one on their
        // bottom or right edge, as the last row's or column's is, is.
        let inside =
            |point: Pixels, start: Pixels, length: Pixels| point > start && point <= start + length;
        (inside(at.x, cells.origin.x, cells.size.width)
            && inside(at.y, cells.origin.y, cells.size.height))
        .then(|| at - grid.origin)
    }

    /// The handle, drawn over the cells.
    pub(crate) fn fill_handle(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let at = self.handle_at(cx)?;
        let colors = self.colors(cx);
        let theme = cx.theme();
        // The handle's side is the theme's small spacing.
        let side = theme.semantic_tokens().spacing.sm;
        Some(
            div()
                .debug_selector(|| "fill-handle".into())
                .absolute()
                .left(at.x - side / 2.)
                .top(at.y - side / 2.)
                .size(side)
                .bg(colors.caret)
                .border_1()
                .border_color(colors.background)
                .cursor(CursorStyle::Crosshair)
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, _: &MouseDownEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        cx.stop_propagation();
                        // The handle is not drawn on a read-only table;
                        // should the table become one under the pointer,
                        // it says so and is not taken hold of.
                        let refused = this.state.update(cx, GridState::refuse_read_only);
                        if !refused {
                            this.drag = Some(Drag::Fill { to: None, row: None });
                        }
                        cx.notify();
                    }),
                ),
        )
    }

    /// Follows the pointer while the handle is dragged.
    pub(crate) fn fill_drag(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let to = match self.hit(at) {
            Hit::Cell { row, column } => Some(Cell { row, column }),
            _ => None,
        };
        if !matches!(self.drag, Some(Drag::Fill { to: held, .. }) if held == to) {
            let row = to.and_then(|to| self.state.update(cx, |state, _| state.row_id(to.row)));
            self.drag = Some(Drag::Fill { to, row });
            cx.notify();
        }
    }

    /// After the rows change under a held handle (a sort, a filter, a
    /// row added or deleted), the cell it points to stays on its row:
    /// it moves to where that row is now, or, if the row is gone, the
    /// handle points nowhere until the pointer moves. A cell on a row
    /// without an ID, such as a group's, keeps its place.
    pub(crate) fn follow_fill(&mut self, cx: &mut Context<Self>) {
        let Some(Drag::Fill { to: Some(to), row: Some(id) }) = self.drag else { return };
        let now = self.state.update(cx, |state, _| state.row_position(id));
        let to = now.map(|row| Cell { row, ..to });
        self.drag = Some(Drag::Fill { to, row: to.map(|_| id) });
        cx.notify();
    }

    /// Lets go of the handle: fills to the cell it was let go over.
    pub(crate) fn fill_release(&mut self, cx: &mut Context<Self>) {
        if let Some(Drag::Fill { to: Some(to), .. }) = self.drag {
            self.state.update(cx, |state, cx| _ = state.fill_to(to, cx));
        }
    }

    /// The cells a fill dragged to now would cover, outlined while the
    /// handle is held.
    pub(crate) fn fill_preview(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let Some(Drag::Fill { to: Some(to), .. }) = self.drag else { return None };
        let (rows, columns) = self.state.update(cx, |state, _| fill_span(state, to))?;
        let first = self.cell_bounds(rows.0, columns.0)?;
        let last = self.cell_bounds(rows.1, columns.1)?;
        let span = Bounds::from_corners(first.origin, last.bottom_right());
        // The part off screen, or under the header, is cut away.
        let span = span.intersect(&self.cell_area()?);
        if span.size.width <= Pixels::ZERO || span.size.height <= Pixels::ZERO {
            return None;
        }
        let grid = self.bounds();
        let caret = self.colors(cx).caret;
        Some(
            div()
                .debug_selector(|| "fill-preview".into())
                .absolute()
                .left(span.origin.x - grid.origin.x)
                .top(span.origin.y - grid.origin.y)
                .w(span.size.width)
                .h(span.size.height)
                .border_2()
                .border_dashed()
                .border_color(caret),
        )
    }
}

impl GridView {
    /// Where the last frame drew cells, in the window: the grid less
    /// its header.
    pub(crate) fn cell_area(&self) -> Option<Bounds<Pixels>> {
        let frame = self.frame.borrow();
        let (layout, viewport) = (frame.layout.as_ref()?, frame.viewport.as_ref()?);
        let header = px(layout.header);
        let origin = frame.origin + Point::new(Pixels::ZERO, header);
        let size = ui::size(px(viewport.width), px(viewport.height) - header);
        Some(Bounds::new(origin, size))
    }
}

/// The rows and columns a fill to `to` would cover, the selection
/// included; `None` when `to` is inside it.
fn fill_span(state: &mut GridState, to: Cell) -> Option<((usize, usize), (usize, usize))> {
    let range = state.selection().ranges.last().copied()?;
    let ((top, bottom), (left, right)) = (range.rows(), range.columns());
    if to.row > bottom || to.row < top {
        Some(((top.min(to.row), bottom.max(to.row)), (left, right)))
    } else if to.column > right || to.column < left {
        Some(((top, bottom), (left.min(to.column), right.max(to.column))))
    } else {
        None
    }
}
