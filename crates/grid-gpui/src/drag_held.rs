// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A drag held by the pointer: where it lands, and the steps it takes
//! past an edge.

use grid_interact::Cell;
use grid_layout::{Hit, Viewport};
use ui::{Context, Pixels, Point};

use crate::pointer::Drag;
use crate::view::GridView;

/// The most rows one frame scrolls while a drag holds the pointer past
/// an edge.
const MOST_ROWS_A_FRAME: f32 = 8.;

/// Where a drag held at a point lands: see [`GridView::held_at`].
pub(crate) struct HeldAt {
    /// The scroll offsets after this step, and whether they changed.
    pub(crate) scroll: (f64, f64),
    pub(crate) moved: bool,
    /// The cell pointed to, kept inside the cells drawn.
    pub(crate) hit: Hit,
    /// Whether the point is in the lower half of that cell's row.
    pub(crate) lower: bool,
    /// The rows drawn after this step: pinned at the top, scrolling,
    /// and pinned at the bottom.
    pub(crate) bands: [std::ops::Range<usize>; 3],
}

impl GridView {
    /// Extends the selection to the cell under the pointer. With the
    /// pointer past an edge, scrolls that way and keeps scrolling,
    /// faster the further out it is, for as long as the drag is held.
    pub(crate) fn drag_select(&mut self, cx: &mut Context<Self>) {
        let Some(Drag::Select { at }) = self.drag else { return };
        let Some(held) = self.held_at(at, true, true) else { return };
        self.state.update(cx, |state, cx| {
            state.scroll_to(held.scroll.0, held.scroll.1, cx);
            if let Hit::Cell { row, column } = held.hit
                && !state.is_group(row)
            {
                state.drag_to(Cell { row, column }, cx);
            }
        });
        // The change redraws the grid, and drawing it takes the next step.
        self.autoscroll = held.moved;
    }

    /// Takes the next step of a drag held past an edge.
    pub(crate) fn drag_step(&mut self, cx: &mut Context<Self>) {
        match self.drag {
            Some(Drag::Select { .. }) => self.drag_select(cx),
            Some(Drag::Rows { .. }) => self.row_drag(cx),
            Some(Drag::Numbers { at }) => self.number_drag(at, cx),
            _ => {}
        }
    }

    /// What a drag held at `at` points to: the cell under the pointer,
    /// or with the pointer past an edge, the nearest cell inside, and
    /// the scroll that takes one step that way. Sideways only when
    /// `across`; not at all unless `step`, which points into the cells
    /// as they are drawn now.
    pub(crate) fn held_at(&self, at: Point<Pixels>, across: bool, step: bool) -> Option<HeldAt> {
        let frame = self.frame.borrow();
        let (Some(layout), Some(view)) = (&frame.layout, &frame.viewport) else { return None };
        let local = at - frame.origin;
        let (x, y) = (f32::from(local.x), f32::from(local.y));
        let (left, top) = (0.0, layout.header);
        let right = view.width.min((layout.columns.total() - view.scroll_x) as f32);
        let bottom = view.height.min(top + (layout.rows.total() - view.scroll_y) as f32);
        let past = |at: f32, low: f32, high: f32| {
            if at < low {
                at - low
            } else if at > high {
                at - high
            } else {
                0.0
            }
        };
        let row = frame.row_height.max(1.0);
        let most = row * MOST_ROWS_A_FRAME;
        let down = if step { past(y, top, view.height) } else { 0.0 };
        let rows = if down == 0.0 { 0.0 } else { down.signum() * row + down };
        let sideways = if across && step { past(x, left, view.width) } else { 0.0 };
        let step = (sideways.clamp(-most, most), rows.clamp(-most, most));
        let (max_x, max_y) = layout.max_scroll(view);
        let scroll = (
            (view.scroll_x + f64::from(step.0)).clamp(0.0, max_x),
            (view.scroll_y + f64::from(step.1)).clamp(0.0, max_y),
        );
        let moved = scroll != (view.scroll_x, view.scroll_y);
        let scrolled = Viewport { scroll_x: scroll.0, scroll_y: scroll.1, ..*view };
        let inside =
            (x.clamp(left, (right - 1.0).max(left)), y.clamp(top, (bottom - 1.0).max(top)));
        let hit = layout.hit(&scrolled, inside.0, inside.1);
        let lower = match hit {
            Hit::Cell { row, column } => layout
                .cell_rect(&scrolled, row, column)
                .is_some_and(|rect| inside.1 >= rect.y + rect.height / 2.0),
            _ => false,
        };
        let [top, middle, bottom] = layout.visible_rows(&scrolled);
        let bands = [top.indices, middle.indices, bottom.indices];
        Some(HeldAt { scroll, moved, hit, lower, bands })
    }
}
