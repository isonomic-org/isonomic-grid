// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the last frame laid out, shared between the element that
//! draws the grid and the view that answers the pointer and keys.

use std::cell::RefCell;
use std::rc::Rc;

use grid_interact::Cell;
use grid_layout::{GridLayout, Viewport};
use ui::{Bounds, Pixels, Point};

use crate::lines::LineCache;

/// What the last frame laid out, kept for hit testing and paging.
#[derive(Default)]
pub struct Frame {
    pub layout: Option<GridLayout>,
    pub viewport: Option<Viewport>,
    /// The merged areas the frame drew.
    pub merges: std::rc::Rc<grid_layout::Merges>,
    pub origin: Point<Pixels>,
    /// Where the grid was drawn in the window, header included.
    pub bounds: Bounds<Pixels>,
    /// Cells painted, header included.
    pub painted: usize,
    /// Rows in the scrolling band.
    pub page: usize,
    /// The yes-or-no cells drawn as boxes, by view position, and
    /// whether each was checked.
    pub checks: Vec<(Cell, bool)>,
    /// The cells drawn on a color of their row's, by view position:
    /// a group row's or a stripe.
    pub washes: Vec<(Cell, ui::Hsla)>,
    /// Cells of choices cut after their last whole pill, and how many
    /// choices the count after it says were left out.
    pub(crate) pill_counts: Vec<(crate::lines::CellKey, usize)>,
    /// Shaped cell text, kept between frames.
    pub lines: LineCache,
    /// The lines under rows, one per row.
    pub(crate) rules: Vec<Bounds<Pixels>>,
    /// What assistive technology is given of the titles and cells in
    /// view, and the rows and columns there are, kept while one is
    /// connected or a host asked for it.
    pub nodes: Vec<crate::a11y::AccessibleNode>,
    pub counts: (usize, usize),
    /// The last change of the sort to say, with its count.
    pub said: Option<(u64, String)>,
    /// Where the view last put the new-row line: `Some(None)` under
    /// the body, `Some(Some(top))` after the last row; `None` hidden.
    pub(crate) new_row: Option<Option<f32>>,
    /// Keep `nodes` with no assistive technology connected.
    pub describe: bool,
    pub scale: f32,
    /// The spans of column groups drawn: level, title and bounds.
    pub spans: Vec<(usize, String, Bounds<Pixels>)>,
    /// The sort marks drawn: each title's shown column and where its
    /// icon went.
    pub sort_marks: Vec<(usize, Bounds<Pixels>)>,
    /// Where the active cell's outline was drawn.
    pub outline: Option<Bounds<Pixels>>,
    /// The lines under group rows, in their own color.
    pub(crate) group_rules: Vec<Bounds<Pixels>>,
    /// The borders a host's rule put on cells, each with the part of
    /// the grid it shows in.
    pub(crate) borders: Vec<(Bounds<Pixels>, Bounds<Pixels>)>,
    /// The boxes of the column of row boxes, when it is shown.
    pub(crate) gutter: Vec<crate::gutter::GutterBox>,
    /// The row numbers drawn, and the corner above them.
    pub(crate) numbers: Vec<crate::row_numbers::NumberSlot>,
    /// A row's height without a detail band, in pixels.
    pub row_height: f32,
    /// The height of the rows' cells, without a detail band, in
    /// pixels: of most rows, and of each row of a height of its own, by
    /// view position.
    pub(crate) cells: (f32, std::collections::HashMap<usize, f32>),
    /// How many rows of the header lie under its titles.
    pub(crate) below: f32,
}

pub type SharedFrame = Rc<RefCell<Frame>>;
