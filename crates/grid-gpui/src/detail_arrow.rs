// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The arrow on a row that can show a detail band: drawn at the start
//! of its first cell, pressed to open or close the band, and told to
//! assistive technology as whether the row is open.

use ui::{App, Context, Pixels, Point, Window};

use crate::element::PADDING_REMS;
use crate::state::GridState;
use crate::view::GridView;

/// How wide a detail arrow is taken to be, in rems, with room to spare
/// for a press, when nothing follows it but the text.
const DETAIL_ARROW_REMS: f32 = 1.25;
/// How wide a detail arrow and its space are drawn, in rems, where a
/// tree's arrow follows it.
pub(crate) const DETAIL_ARROW_DRAWN_REMS: f32 = 0.875;

impl GridState {
    /// Whether a view row can show a detail band: rows have one, it is
    /// a loaded data row, and it is not pinned.
    pub(crate) fn can_show_detail(&mut self, row: usize) -> bool {
        if !self.has_bands() || self.row_id(row).is_none() {
            return false;
        }
        let count = self.row_count();
        let lead = self.row_pins.leading.min(count);
        let tail = count - self.row_pins.trailing.min(count - lead);
        (lead..tail).contains(&row)
    }

    /// Whether a view row's first cell draws the detail arrow: the row
    /// can show a band and the cell is not a yes-or-no box, which is
    /// drawn where the arrow would be. Such a row's band opens by key.
    fn shows_detail_arrow(&mut self, row: usize) -> bool {
        !self.is_check(0) && self.can_show_detail(row)
    }

    /// Whether a view row's band is open, for a row that can show one.
    pub(crate) fn detail_open(&mut self, row: usize) -> Option<bool> {
        if !self.can_show_detail(row) {
            return None;
        }
        let id = self.row_id(row)?;
        Some(self.is_detail_open(id))
    }

    /// Whether the rows have arrows of a tree of their own: a tree or
    /// a pivot's row groups. The detail arrow is then drawn hollow, so
    /// the two are told apart.
    fn has_tree_arrows(&self) -> bool {
        self.query.tree.is_some() || self.pivot.is_some()
    }

    /// What a cell shows before its text: in the first column the
    /// detail arrow, then a tree row's indent and arrow.
    pub(crate) fn row_prefix(&mut self, row: usize, column: usize) -> Option<String> {
        let shown = column == 0 && self.shows_detail_arrow(row);
        let detail = match (shown, self.detail_open(row)) {
            (true, Some(open)) => match (self.has_tree_arrows(), open) {
                (false, false) => "▸ ",
                (false, true) => "▾ ",
                (true, false) => "▹ ",
                (true, true) => "▿ ",
            },
            _ => "",
        };
        let tree = match self.is_tree_column(row, column) {
            true => self.tree_prefix(row),
            false => None,
        };
        match (detail, tree) {
            ("", tree) => tree,
            (detail, tree) => Some(format!("{detail}{}", tree.unwrap_or_default())),
        }
    }

    /// How far a tree's arrow in this cell is pushed right by a detail
    /// arrow before it, in rems.
    pub(crate) fn detail_arrow_rems(&mut self, row: usize, column: usize) -> f32 {
        match column == 0 && self.shows_detail_arrow(row) {
            true => DETAIL_ARROW_DRAWN_REMS,
            false => 0.0,
        }
    }

    /// A number that changes whenever what a cell shows may change
    /// without its row's data changing: a band or a group opened or
    /// closed, rows pinned, a new zone, or a new result. Lines kept by
    /// cell hold for one value.
    pub(crate) fn shown_version(&mut self) -> u64 {
        let data = self.data_version();
        let result = match self.is_paged() {
            true => self.forget_drawn_result(),
            false => {
                let result = self.result();
                self.result_generation(result)
            }
        };
        let rems = self.detail_rems().map_or(0, |rems| u64::from(rems.to_bits()))
            ^ ((self.folded_columns().len() as u64) << 40);
        let mut hash = 0xcbf2_9ce4_8422_2325_u64;
        let pins = (self.row_pins.leading as u64) << 32 | self.row_pins.trailing as u64;
        // A new zone writes every date-time anew.
        let zone = u64::from(self.zone().cast_unsigned());
        for part in [data, result, self.details_version(), rems, pins, zone] {
            hash = (hash ^ part).wrapping_mul(0x0100_0000_01b3);
        }
        hash
    }
}

impl GridView {
    /// Whether a press at a point falls on a row's detail arrow, at the
    /// start of its first cell.
    pub(crate) fn on_detail_arrow(
        &self,
        row: usize,
        column: usize,
        at: Point<Pixels>,
        window: &Window,
        cx: &mut App,
    ) -> bool {
        if column != 0 {
            return false;
        }
        let (can, tree) = self.state.update(cx, |state, _| {
            let tree = state.is_tree_column(row, 0) && state.tree_node(row).is_some();
            (state.shows_detail_arrow(row), tree)
        });
        let Some(cell) = self.cell_bounds(row, column).filter(|_| can) else { return false };
        // Where a tree's arrow follows, the press is the detail
        // arrow's only up to where that one starts.
        let width = if tree { DETAIL_ARROW_DRAWN_REMS } else { DETAIL_ARROW_REMS };
        let reach = f32::from(window.rem_size()) * (PADDING_REMS + width);
        f32::from(at.x - cell.origin.x) < reach
    }

    /// Opens or closes the detail band of the active row, as Alt with
    /// Enter does; nothing while a cell is being edited or on a row that
    /// shows no band.
    pub(crate) fn toggle_active_detail(&mut self, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            if state.editing().is_none() {
                let row = state.selection().active.row;
                state.toggle_detail(row, cx);
            }
        });
    }
}
