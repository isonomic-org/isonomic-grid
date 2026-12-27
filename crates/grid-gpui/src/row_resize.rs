// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Resizing rows with the pointer: the bottom edge of a row's number
//! takes the resize cursor and, dragged, sets the row's height, or the
//! height of every row selected with it. Escape puts the heights back;
//! a double click takes the heights away, fitting the rows to their one
//! line again.

use grid_core::RowId;
use ui::component::ActiveTheme as _;
use ui::{Context, InteractiveElement as _, IntoElement, Pixels, Point, Styled as _, Window, div};

use crate::pointer::Drag;
use crate::row_heights::MOST_ROW_REMS;
use crate::view::GridView;

/// How close to a row's bottom edge, in rems, the pointer takes hold of
/// the edge in the column of row numbers.
const ROW_GRIP_REMS: f32 = 0.25;

/// What a drag of a row's edge holds to put back on Escape: each row's
/// height before, and every row's.
pub(crate) struct HeldHeights {
    rows: Vec<(RowId, Option<f32>)>,
    every: Option<f32>,
}

impl GridView {
    /// The row whose bottom edge in the column of row numbers is within
    /// reach of a point, as last drawn.
    pub(crate) fn row_edge_at(&self, at: Point<Pixels>, window: &Window) -> Option<usize> {
        let grip = window.rem_size() * ROW_GRIP_REMS;
        let frame = self.frame.borrow();
        let near = frame.numbers.iter().filter_map(|slot| {
            let row = slot.row?;
            let shown = slot.within.intersect(&slot.slot);
            let edge = slot.slot.bottom();
            let across = shown.left() <= at.x && at.x < shown.right();
            let seen = shown.top() <= edge && edge <= slot.within.bottom();
            let off = (at.y - edge).abs();
            (across && seen && off <= grip).then_some((f32::from(off), row))
        });
        near.min_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, row)| row)
    }

    /// A press on a row's edge: holds the heights to put back and starts
    /// the drag; a double click fits the rows instead. Whether the press
    /// was on an edge.
    pub(crate) fn row_edge_press(
        &mut self,
        at: Point<Pixels>,
        clicks: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(row) = self.row_edge_at(at, window) else { return false };
        let Some(height) = self.row_number_bounds(Some(row)).map(|slot| slot.size.height) else {
            return false;
        };
        let held = self.state.update(cx, |state, cx| {
            if clicks == 2 {
                state.set_heights_at(row, None, cx);
                return None;
            }
            let targets = state.height_targets(row)?;
            let rows: Vec<_> = targets.iter().map(|id| (*id, state.row_height(*id))).collect();
            Some(HeldHeights { rows, every: state.every_row_height() })
        });
        if clicks == 2 {
            return true;
        }
        let held = held.unwrap_or_else(|| {
            let state = self.state.read(cx);
            let rows = state.row_heights().into_iter().map(|(id, rems)| (id, Some(rems))).collect();
            HeldHeights { rows, every: state.every_row_height() }
        });
        let height = f32::from(height);
        self.drag = Some(Drag::RowHeight { row, from: at.y, height, held });
        cx.notify();
        true
    }

    /// The drag of a row's edge: the rows become as tall as the row was
    /// and as far as the pointer went, between the density's height and
    /// the most a row can be.
    pub(crate) fn row_edge_drag(
        &mut self,
        at: Point<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(Drag::RowHeight { row, from, height, .. }) = &self.drag else { return };
        let (row, rem) = (*row, f32::from(window.rem_size()));
        let wanted = height + f32::from(at.y - *from);
        self.state.update(cx, |state, cx| {
            let least = state.details.row_height / rem;
            let rems = (wanted / rem).clamp(least, MOST_ROW_REMS);
            state.set_heights_at(row, Some(rems), cx);
        });
    }

    /// Escape during a drag of a row's edge: the heights go back to what
    /// they were. Whether one was being dragged.
    pub(crate) fn cancel_row_edge(&mut self, cx: &mut Context<Self>) -> bool {
        if !matches!(self.drag, Some(Drag::RowHeight { .. })) {
            return false;
        }
        let Some(Drag::RowHeight { held, .. }) = self.drag.take() else { return false };
        self.state.update(cx, |state, cx| {
            if held.every != state.every_row_height() {
                state.clear_row_heights(cx);
                state.set_every_row_height(held.every, cx);
            }
            for (id, rems) in held.rows {
                state.set_row_height(id, rems, cx);
            }
        });
        cx.notify();
        true
    }

    /// Whether the pointer holds or rests on a row's edge.
    pub(crate) fn on_row_edge(&self) -> bool {
        matches!(self.drag, Some(Drag::RowHeight { .. })) || self.over_row_edge.is_some()
    }

    /// The line along the row edge under the pointer, in the hover wash,
    /// or the press wash while it is dragged.
    pub(crate) fn row_edge_mark(
        &mut self,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let (row, held) = match &self.drag {
            Some(Drag::RowHeight { row, .. }) => (*row, true),
            _ => (self.over_row_edge?, false),
        };
        let slot = self.row_number_bounds(Some(row))?;
        let grid = self.bounds().origin;
        let colors = self.colors(cx);
        let wash = if held { colors.header_pressed } else { colors.header_hover };
        let thickness = cx.theme().semantic_tokens().spacing.xxs;
        Some(
            div()
                .debug_selector(|| "row-edge".into())
                .absolute()
                .left(slot.origin.x - grid.x)
                .top(slot.bottom() - grid.y - thickness / 2.)
                .w(slot.size.width)
                .h(thickness)
                .bg(wash),
        )
    }

    /// The keys that make the active row, or the rows selected with it,
    /// a step taller or shorter, from its height as last drawn.
    pub(crate) fn step_row_height(&mut self, up: bool, window: &Window, cx: &mut Context<Self>) {
        let active = self.state.read(cx).selection().active;
        let Some(cell) = self.cell_bounds(active.row, active.column) else { return };
        let at = (f32::from(cell.size.height), f32::from(window.rem_size()));
        self.state.update(cx, |state, cx| state.step_row_height(up, at, cx));
    }
}
