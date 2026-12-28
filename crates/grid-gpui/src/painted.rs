// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What one frame paints: the theme's colors for it, and each cell
//! as laid out, with its text and states.

use grid_layout::{Axis, Band};
use ui::{Bounds, Hsla, Pixels};

use crate::lines::{CellKey, Line};

#[derive(Clone, Copy)]
pub struct Colors {
    pub background: Hsla,
    pub foreground: Hsla,
    pub muted: Hsla,
    pub border: Hsla,
    pub selection: Hsla,
    pub caret: Hsla,
    pub error: Hsla,
    /// Under the pointer, and held by it, on a header or group row.
    pub hover: Hsla,
    pub pressed: Hsla,
    /// Behind a cell changed elsewhere a moment ago.
    pub flash: Hsla,
    /// Behind a cell whose edit the source has not answered.
    pub pending: Hsla,
    /// Behind the column titles, and the washes over them.
    pub header: Hsla,
    pub header_hover: Hsla,
    pub header_pressed: Hsla,
    /// Behind a group row, and every second row, when set.
    pub group: Option<Hsla>,
    pub stripe: Option<Hsla>,
    /// A link's text and underline, and the pills behind choices.
    pub link: Hsla,
    pub pill: Hsla,
    /// The fills of options' pills, by color token, in
    /// [`grid_formats::OPTION_COLORS`] order.
    pub options: [Hsla; 7],
    /// The line under a group row.
    pub group_line: Hsla,
    /// The theme's accent, success, warning, danger and info colors,
    /// which style rules name.
    pub tokens: [Hsla; 5],
}

/// What the pointer rests on or holds, which those cells answer with
/// a tint: a header column, whether it is held, and a group row.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Tint {
    pub header: Option<usize>,
    pub pressed: bool,
    pub group: Option<usize>,
    /// The row box under the pointer: `Some(None)` for the header's.
    pub check: Option<Option<usize>>,
    /// Whether that box is held.
    pub check_held: bool,
    /// The row number under the pointer, or the corner for
    /// `Some(None)`, and whether it is held.
    pub number: Option<Option<usize>>,
    pub number_held: bool,
    /// The yes-or-no box or link text under the pointer, by cell.
    pub part: Option<grid_interact::Cell>,
    /// A link under the pointer, and whether it is its open icon.
    pub link: Option<(grid_interact::Cell, bool)>,
    /// A rating's star under the pointer, from 1, by cell.
    pub star: Option<(grid_interact::Cell, u32)>,
    /// The cell a finger rests on, washed as pressed.
    pub touched: Option<grid_interact::Cell>,
}

impl Colors {
    /// The fill of an option's pill of this color.
    pub(crate) fn option(&self, color: grid_formats::OptionColor) -> Hsla {
        let at = grid_formats::OPTION_COLORS.iter().position(|(_, known)| *known == color);
        at.and_then(|at| self.options.get(at).copied()).unwrap_or(self.pill)
    }
}

impl Tint {
    /// What a cell of the body is tinted: 1 for a group row under the
    /// pointer, 3 for a cell whose box or link is (a link with the
    /// command key held), 2 for a link's text and 4 for its open icon,
    /// and 2 for the cell a finger rests on.
    pub(crate) fn cell(&self, group: bool, cell: grid_interact::Cell) -> u8 {
        match () {
            _ if group && self.group == Some(cell.row) => 1,
            _ if !group && self.part == Some(cell) => 3,
            _ if !group && self.link == Some((cell, true)) => crate::link_parts::ICON_TINT,
            _ if !group && self.link == Some((cell, false)) => crate::link_parts::TEXT_TINT,
            _ if !group && self.star.is_some_and(|(at, _)| at == cell) => {
                let star = self.star.map_or(0, |(_, star)| star.min(16) as u8);
                crate::rich_art::STAR_TINT + star
            }
            _ if self.touched == Some(cell) => 2,
            _ => 0,
        }
    }
}

pub struct Painted {
    pub(crate) bounds: Bounds<Pixels>,
    /// Empty when `line` already holds the cell's shaped text.
    pub(crate) text: String,
    pub(crate) line: Option<Line>,
    /// The row and column a data cell shows, to keep its line by.
    pub(crate) key: Option<CellKey>,
    pub(crate) right: bool,
    /// Cells that share a number do not overlap and are painted
    /// together; a higher number is painted over a lower one.
    pub(crate) band: u8,
    /// A column title: drawn in the muted color.
    pub(crate) header: bool,
    /// In a pinned row or column, or the header: drawn over whatever
    /// scrolls beneath it, on its own background.
    pub(crate) opaque: bool,
    /// What the cell's outline may be drawn within, so that an active
    /// cell scrolled partly under a pinned band is cut off by it.
    pub(crate) within: Bounds<Pixels>,
    pub(crate) selected: bool,
    /// 1 under the pointer, 2 held by it, 3 a box or link under it.
    pub(crate) tint: u8,
    /// The cell the keyboard acts on.
    pub(crate) active: bool,
    /// 1 flashing, 2 pending, 3 failed: see [`grid_interact::Mark`].
    /// 4 is a row not loaded yet.
    pub(crate) mark: u8,
    /// How strong a flash is drawn, from 1 down as it fades.
    pub(crate) fade: f32,
    /// A yes-or-no cell, drawn as a box: whether it is checked.
    pub(crate) check: Option<bool>,
    /// Being edited: where the caret is, what is being composed, and
    /// whether the last commit was refused.
    pub(crate) editing: Option<EditPaint>,
    /// Behind the cell for its row: a group row's color or a stripe.
    pub(crate) wash: Option<Hsla>,
    /// What the column's painter draws besides, or instead of, text.
    pub(crate) art: Option<crate::painters::Art>,
    /// A sorted column's title: the shown column and its sort mark,
    /// drawn at the title's end.
    pub(crate) sort: Option<(usize, crate::sorting::SortMark)>,
    /// A cell of a column whose text wraps onto as many lines as fit.
    pub(crate) wrap: bool,
    /// What style rules give the cell.
    pub(crate) styled: Option<crate::style_rules::Styled>,
}

impl Painted {
    /// A cell of the header: a column's title or a group of columns.
    pub(crate) fn header(
        bounds: Bounds<Pixels>,
        text: String,
        right: bool,
        pinned: bool,
        within: Bounds<Pixels>,
        tint: u8,
    ) -> Self {
        Self {
            bounds,
            text,
            line: None,
            key: None,
            right,
            band: 3 + u8::from(pinned),
            header: true,
            opaque: true,
            within,
            selected: false,
            tint,
            active: false,
            mark: 0,
            fade: 1.0,
            check: None,
            editing: None,
            wash: None,
            art: None,
            sort: None,
            wrap: false,
            styled: None,
        }
    }
}

pub(crate) struct EditPaint {
    pub(crate) caret: usize,
    pub(crate) marked: Option<std::ops::Range<usize>>,
    pub(crate) refused: bool,
}

/// A band's rows or columns: each with its place, its start, its size
/// and whether it is pinned.
pub(crate) fn slots(band: &Band, axis: &Axis) -> Vec<(usize, f32, f32, bool)> {
    let mut at = band.start;
    band.indices
        .clone()
        .map(|index| {
            let size = axis.size(index);
            let slot = (index, at, size, band.pinned);
            at += size;
            slot
        })
        .collect()
}
