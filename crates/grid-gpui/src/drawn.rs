// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the last frame drew, and where: for a host's own checks and
//! tests, and for pointing at a cell or a title.

use std::ops::Range;

use ui::{Bounds, Context, Pixels, Point, point, px, size};

use crate::view::GridView;

impl GridView {
    /// How many cells the last frame painted, header included.
    #[doc(hidden)]
    pub fn painted_cells(&self) -> usize {
        self.frame.borrow().painted
    }

    /// The text a data cell was last painted with, while its line is
    /// still kept: what is on the screen, which is the cell's text only
    /// if nothing stale was drawn.
    pub fn drawn_text(&self, row: usize, column: usize, cx: &mut Context<Self>) -> Option<String> {
        let key = self
            .state
            .update(cx, |state, _| Some((state.row_id(row)?, *state.columns.get(column)?)))?;
        self.frame.borrow().lines.drawn(key).map(str::to_owned)
    }

    /// How many choices the last frame left out of a data cell too
    /// narrow for them, counted after its last whole pill. `None` when
    /// every choice was drawn, or the cell was not.
    #[doc(hidden)]
    pub fn drawn_pill_count(
        &self,
        row: usize,
        column: usize,
        cx: &mut Context<Self>,
    ) -> Option<usize> {
        let key = self
            .state
            .update(cx, |state, _| Some((state.row_id(row)?, *state.columns.get(column)?)))?;
        let frame = self.frame.borrow();
        frame.pill_counts.iter().find(|(at, _)| *at == key).map(|(_, count)| *count)
    }

    /// Whether the last frame drew a data cell as a yes-or-no box, and
    /// if so whether it was checked. `None` for a cell not drawn, or
    /// not drawn as a box.
    pub fn drawn_check(&self, row: usize, column: usize) -> Option<bool> {
        let frame = self.frame.borrow();
        let at = grid_interact::Cell { row, column };
        frame.checks.iter().find(|(cell, _)| *cell == at).map(|(_, checked)| *checked)
    }

    /// How many cell texts were served from the shaped-line cache, and
    /// how many had to be shaped, since the last call.
    #[doc(hidden)]
    pub fn take_line_counts(&self) -> (usize, usize) {
        self.frame.borrow_mut().lines.take_counts()
    }

    /// The most cell texts any one frame shaped since the last call.
    #[doc(hidden)]
    pub fn take_line_peak(&self) -> usize {
        self.frame.borrow_mut().lines.take_peak()
    }

    /// How many cells the last frame left empty for a later frame to
    /// shape and draw.
    #[doc(hidden)]
    pub fn deferred_lines(&self) -> usize {
        self.frame.borrow().lines.deferred()
    }

    /// Where the last frame drew the active cell's outline, which shows
    /// where the keyboard is: the cell, or a group row's whole row.
    /// `None` while a cell is being edited or the active cell is out of
    /// view.
    pub fn focus_outline(&self) -> Option<Bounds<Pixels>> {
        self.frame.borrow().outline
    }

    /// The spans of column groups the last frame drew above the
    /// titles: level, title and where.
    pub fn drawn_column_groups(&self) -> Vec<(usize, String, Bounds<Pixels>)> {
        self.frame.borrow().spans.clone()
    }

    /// The sort marks the last frame drew at the end of sorted titles:
    /// each one's shown column and where its arrow icon went.
    pub fn drawn_sort_marks(&self) -> Vec<(usize, Bounds<Pixels>)> {
        self.frame.borrow().sort_marks.clone()
    }

    /// The rows in the scrolling band of the last frame.
    pub fn visible_rows(&self) -> Range<usize> {
        let frame = self.frame.borrow();
        match (&frame.layout, &frame.viewport) {
            (Some(layout), Some(viewport)) => layout.visible_rows(viewport)[1].indices.clone(),
            _ => 0..0,
        }
    }

    /// Where a cell was laid out in the last frame, in the window.
    pub fn cell_bounds(&self, row: usize, column: usize) -> Option<Bounds<Pixels>> {
        self.cell_bounds_in(&self.frame.borrow(), row, column)
    }

    /// A point in the middle of a column's title, in the window, with
    /// rows or none; `None` for a column with no part in view: scroll
    /// it into view first. A column partly in view gives the middle of
    /// its whole title, which may lie past what shows.
    pub fn header_point(&self, column: usize) -> Option<Point<Pixels>> {
        let frame = self.frame.borrow();
        let layout = frame.layout.as_ref()?;
        // Where the column is in view, rows or none.
        let viewport = frame.viewport.as_ref()?;
        let bands = layout.visible_columns(viewport);
        let slots = bands.iter().flat_map(|band| crate::painted::slots(band, &layout.columns));
        let (_, x, width, _) = slots.into_iter().find(|slot| slot.0 == column)?;
        Some(point(
            frame.origin.x + px(x + width / 2.0),
            // The middle of the titles' row, under any column groups.
            frame.origin.y
                + px(layout.header - frame.row_height.min(layout.header) * (0.5 + frame.below)),
        ))
    }

    fn cell_bounds_in(
        &self,
        frame: &crate::element::Frame,
        row: usize,
        column: usize,
    ) -> Option<Bounds<Pixels>> {
        let layout = frame.layout.as_ref()?;
        let mut rect = layout.cell_rect(frame.viewport.as_ref()?, row, column)?;
        // A row taller by its detail band keeps its cells' height.
        let cells = frame.cells.1.get(&row).copied().unwrap_or(frame.cells.0);
        if cells > 0.0 {
            rect.height = rect.height.min(cells);
        }
        Some(Bounds::new(
            frame.origin + point(px(rect.x), px(rect.y)),
            size(px(rect.width), px(rect.height)),
        ))
    }

    /// A point on a column's right edge in the header.
    pub fn header_edge(&self, column: usize) -> Option<Point<Pixels>> {
        let frame = self.frame.borrow();
        let width = frame.layout.as_ref()?.columns.size(column);
        drop(frame);
        Some(self.header_point(column)? + point(px(width / 2.0), px(0.)))
    }
}
