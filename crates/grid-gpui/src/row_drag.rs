// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dragging rows: a handle on the active row's left edge takes hold
//! of the selected rows. While it is held a line between two rows
//! shows where they would go, the grid scrolls when the pointer is
//! held past its top or bottom, and Escape lets go without moving
//! anything. Letting go moves them there as one step of undo (see
//! [`crate::GridState::move_rows`]).

use grid_layout::Hit;
use ui::component::ActiveTheme as _;
use ui::{
    Bounds, Context, CursorStyle, InteractiveElement as _, IntoElement, MouseButton,
    MouseDownEvent, Pixels, Point, Styled as _, div,
};

use crate::pointer::Drag;
use crate::state::GridEvent;
use crate::view::GridView;

impl GridView {
    /// Where the handle sits, from the grid's top left: along the left
    /// edge of the cells, beside the active row, while that row is a
    /// data row on screen and no cell is being edited.
    fn row_handle_at(&self, cx: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        let row = self.state.update(cx, |state, _| {
            let row = state.selection().active.row;
            let shown = state.editing().is_none() && state.column_count() > 0;
            (shown && state.row_id(row).is_some()).then_some(row)
        })?;
        let cells = self.cell_area()?;
        let bounds = self.cell_bounds(row, 0)?;
        let span = Bounds::new(Point::new(cells.origin.x, bounds.origin.y), bounds.size);
        let span = span.intersect(&cells);
        if span.size.height <= Pixels::ZERO || span.size.width <= Pixels::ZERO {
            return None;
        }
        Some(Bounds::new(span.origin - self.bounds().origin, span.size))
    }

    /// The row handle, drawn over the cells.
    pub(crate) fn row_handle(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let at = self.row_handle_at(cx)?;
        let theme = cx.theme();
        // As wide as the theme's smaller spacing, inside the cell's
        // padding, and as tall as the row.
        let width = theme.semantic_tokens().spacing.xs;
        let held = matches!(self.drag, Some(Drag::Rows { .. }));
        Some(
            div()
                .debug_selector(|| "row-handle".into())
                .absolute()
                .left(at.origin.x)
                .top(at.origin.y)
                .w(width)
                .h(at.size.height)
                .bg(if held { theme.caret } else { theme.border })
                .cursor(CursorStyle::OpenHand)
                .occlude()
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(|this, event: &MouseDownEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        cx.stop_propagation();
                        this.hold_rows(event.position, cx);
                    }),
                ),
        )
    }

    /// Takes hold of the selected rows, or says why they cannot move.
    fn hold_rows(&mut self, at: Point<Pixels>, cx: &mut Context<Self>) {
        let refusal = self.state.update(cx, |state, cx| {
            let why = state.row_move_refusal();
            if let Some(why) = why {
                cx.emit(GridEvent::Refused(why.to_owned()));
            }
            why
        });
        if refusal.is_none() {
            self.drag = Some(Drag::Rows { at, to: None });
        }
        cx.notify();
    }

    /// Follows the pointer while the rows are held: the gap nearest
    /// it, between two rows, is where they would go. Past the top or
    /// bottom of the cells, scrolls that way, as a range drag does.
    pub(crate) fn row_drag(&mut self, cx: &mut Context<Self>) {
        let Some(Drag::Rows { at, to: before }) = self.drag else { return };
        let Some(held) = self.held_at(at, false) else { return };
        let to = self.state.update(cx, |state, cx| {
            state.scroll_to(held.scroll.0, held.scroll.1, cx);
            let Hit::Cell { row, .. } = held.hit else { return None };
            let to = (row + usize::from(held.lower)).min(state.row_count());
            (!state.moves_nothing(to)).then_some(to)
        });
        self.drag = Some(Drag::Rows { at, to });
        if to != before {
            cx.notify();
        }
        // The change redraws the grid, and drawing it takes the next step.
        self.autoscroll = held.moved;
    }

    /// Lets go of the rows: moves them to the gap shown, if any.
    pub(crate) fn rows_release(&mut self, cx: &mut Context<Self>) {
        if let Some(Drag::Rows { to: Some(to), .. }) = self.drag {
            self.state.update(cx, |state, cx| state.move_rows(to, cx));
        }
    }

    /// Lets go of a held row or fill handle without doing anything.
    /// Says whether one was held.
    pub(crate) fn cancel_drag(&mut self, cx: &mut Context<Self>) -> bool {
        if !matches!(self.drag, Some(Drag::Rows { .. } | Drag::Fill { .. })) {
            return false;
        }
        self.drag = None;
        self.autoscroll = false;
        cx.notify();
        true
    }

    /// The line between two rows that shows where held rows would go.
    pub(crate) fn row_drop(&mut self, cx: &mut Context<Self>) -> Option<impl IntoElement + use<>> {
        let Some(Drag::Rows { to: Some(to), .. }) = self.drag else { return None };
        let rows = self.state.update(cx, |state, _| state.row_count());
        let y = if to < rows {
            self.cell_bounds(to, 0)?.origin.y
        } else {
            self.cell_bounds(to.checked_sub(1)?, 0)?.bottom()
        };
        // A gap out of sight, as one is while the grid scrolls under
        // a held pointer, is drawn on the edge it lies past.
        let cells = self.cell_area()?;
        let grid = self.bounds().origin;
        let theme = cx.theme();
        let thickness = theme.semantic_tokens().spacing.xxs;
        let top = (y - thickness / 2.).max(cells.origin.y).min(cells.bottom() - thickness);
        Some(
            div()
                .debug_selector(|| "row-drop".into())
                .absolute()
                .left(cells.origin.x - grid.x)
                .top(top - grid.y)
                .w(cells.size.width)
                .h(thickness)
                .bg(theme.caret),
        )
    }
}
