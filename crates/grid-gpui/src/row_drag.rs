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

use crate::pointer::{Drag, HeldAt};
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
        // With row numbers shown, the handle sits in the active row's
        // number, at its left edge.
        if let Some(number) = self.number_shown(row) {
            return Some(Bounds::new(number.origin - self.bounds().origin, number.size));
        }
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
        let colors = self.colors(cx);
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
                .bg(if held { colors.caret } else { colors.border })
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
            self.drag = Some(Drag::Rows { at, over: None });
        }
        cx.notify();
    }

    /// Follows the pointer while the rows are held: the gap nearest
    /// it, between two rows, is where they would go. Past the top or
    /// bottom of the cells, scrolls that way, as a range drag does.
    pub(crate) fn row_drag(&mut self, cx: &mut Context<Self>) {
        let Some(Drag::Rows { at, over: before }) = self.drag else { return };
        let Some(held) = self.held_at(at, false, true) else { return };
        self.state.update(cx, |state, cx| state.scroll_to(held.scroll.0, held.scroll.1, cx));
        let over = self.rows_over(&held, cx);
        self.drag = Some(Drag::Rows { at, over });
        if over != before {
            cx.notify();
        }
        // The change redraws the grid, and drawing it takes the next step.
        self.autoscroll = held.moved;
    }

    /// The row a held pointer is over and whether in its lower half,
    /// when dropping there would move the rows.
    ///
    /// Where a pinned band meets rows scrolled away from it, the gap
    /// beside the band is out of sight and its edge is also the edge
    /// of the first or last row drawn. So that one line means one
    /// place, the band's edge is taken as the gap beside that row.
    fn rows_over(&mut self, held: &HeldAt, cx: &mut Context<Self>) -> Option<(usize, bool)> {
        let Hit::Cell { row, .. } = held.hit else { return None };
        let [top, middle, bottom] = &held.bands;
        let (row, lower) = match (held.lower, middle.is_empty()) {
            (true, false)
                if top.contains(&row) && top.end == row + 1 && middle.start != top.end =>
            {
                (middle.start, false)
            }
            (false, false) if bottom.contains(&row) && bottom.start == row && middle.end != row => {
                (middle.end - 1, true)
            }
            _ => (row, held.lower),
        };
        self.state.update(cx, |state, _| {
            let to = gap(row, lower).min(state.row_count());
            (!state.moves_nothing(to)).then_some((row, lower))
        })
    }

    /// Lets go of the rows. While a line was shown they go to the gap
    /// under the pointer, found again on the rows as they are now, so
    /// rows that came, went or moved since the pointer last moved do
    /// not send them to a place it no longer points at.
    pub(crate) fn rows_release(&mut self, cx: &mut Context<Self>) {
        let Some(Drag::Rows { at, over: Some(_) }) = self.drag else { return };
        let Some(held) = self.held_at(at, false, false) else { return };
        if let Some((row, lower)) = self.rows_over(&held, cx) {
            self.state.update(cx, |state, cx| state.move_rows(gap(row, lower), cx));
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
        let Some(Drag::Rows { over: Some((row, lower)), .. }) = self.drag else { return None };
        // On the edge of the row the pointer is over, where it is drawn,
        // so a gap beside a pinned row is drawn by that row, not where
        // the row after it would be under the pinned band.
        let bounds = self.cell_bounds(row, 0)?;
        let y = if lower { bounds.bottom() } else { bounds.origin.y };
        // A scrolling row cut by a pinned band has its gap on the
        // band's edge.
        let y = match self.pinned_edges() {
            Some((top, bottom)) if (top.0..bottom.0).contains(&row) => y.max(top.1).min(bottom.1),
            _ => y,
        };
        // A gap out of sight, as one is while the grid scrolls under
        // a held pointer, is drawn on the edge it lies past.
        let cells = self.cell_area()?;
        let grid = self.bounds().origin;
        let caret = self.colors(cx).caret;
        let thickness = cx.theme().semantic_tokens().spacing.xxs;
        let top = (y - thickness / 2.).max(cells.origin.y).min(cells.bottom() - thickness);
        Some(
            div()
                .debug_selector(|| "row-drop".into())
                .absolute()
                .left(cells.origin.x - grid.x)
                .top(top - grid.y)
                .w(cells.size.width)
                .h(thickness)
                .bg(caret),
        )
    }
}

impl GridView {
    /// Where the scrolling rows were last drawn between the pinned
    /// bands: the first row after the top band and the band's bottom
    /// edge, and the first row of the bottom band and its top edge.
    /// Without a band, the cells' edge.
    fn pinned_edges(&self) -> Option<((usize, Pixels), (usize, Pixels))> {
        let cells = self.cell_area()?;
        let [top, _, bottom] = {
            let frame = self.frame.borrow();
            frame.layout.as_ref()?.visible_rows(frame.viewport.as_ref()?)
        };
        let top = match top.indices.end.checked_sub(1) {
            Some(last) => (top.indices.end, self.cell_bounds(last, 0)?.bottom()),
            None => (0, cells.origin.y),
        };
        let bottom = if bottom.indices.is_empty() {
            (usize::MAX, cells.bottom())
        } else {
            (bottom.indices.start, self.cell_bounds(bottom.indices.start, 0)?.origin.y)
        };
        Some((top, bottom))
    }
}

/// The view row rows dropped beside `row` go just above.
fn gap(row: usize, lower: bool) -> usize {
    row.saturating_add(usize::from(lower))
}
