// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Master and detail: a band under a row that the host fills with an
//! element of its own, opened and closed by the row's ID. The band
//! makes its row taller; the row's cells keep their height above it.

use std::collections::HashSet;
use std::rc::Rc;

use grid_core::RowId;
use grid_layout::{Axis, Band};
use ui::{
    AnyElement, App, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    Styled as _, Window, div, px,
};

use crate::painted::slots;
use crate::state::GridState;
use crate::view::GridView;

/// What draws a row's detail: the host's element for a row, by its ID.
pub(crate) type DetailFn = Rc<dyn Fn(RowId, &mut Window, &mut App) -> AnyElement>;

/// The tallest a detail band can be, in rems.
const MOST_DETAIL_REMS: f32 = 100.0;

/// The detail bands of a grid: how tall, which rows have one open, and
/// where the last frame drew them.
#[derive(Default)]
pub(crate) struct Details {
    rems: Option<f32>,
    open: HashSet<RowId>,
    /// Each band drawn: its row, its top below the header and its height,
    /// in pixels.
    drawn: Vec<(RowId, f32, f32)>,
    /// The bands moved since the view last drew them.
    moved: bool,
}

/// After a frame laid the rows out: when the bands moved, the view
/// draws again, so they follow their rows at once.
pub(crate) fn follow(state: &ui::Entity<GridState>, view: &ui::Entity<GridView>, cx: &mut App) {
    if state.update(cx, |state, _| std::mem::take(&mut state.details.moved)) {
        view.update(cx, |_, cx| cx.notify());
    }
}

impl GridState {
    /// Gives rows a detail band of this height, in rems, which a row
    /// shows under it while open ([`set_detail_open`](Self::set_detail_open));
    /// `None` takes the bands away. A height that is not a finite number
    /// above zero is `None`; one past a hundred rems is cut there.
    pub fn set_detail_rems(&mut self, rems: Option<f32>, cx: &mut Context<Self>) {
        let rems = rems.filter(|rems| rems.is_finite() && *rems > 0.0);
        self.details.rems = rems.map(|rems| rems.min(MOST_DETAIL_REMS));
        cx.notify();
    }

    /// The height of a detail band, in rems, when rows have one.
    pub fn detail_rems(&self) -> Option<f32> {
        self.details.rems
    }

    /// Opens or closes the detail band of the row with this ID. Held by
    /// the ID, so it stays with the row through sorting and filtering.
    pub fn set_detail_open(&mut self, id: RowId, open: bool, cx: &mut Context<Self>) {
        let changed =
            if open { self.details.open.insert(id) } else { self.details.open.remove(&id) };
        if changed {
            cx.notify();
        }
    }

    /// Whether the row with this ID has its detail band open.
    pub fn is_detail_open(&self, id: RowId) -> bool {
        self.details.open.contains(&id)
    }

    /// Opens or closes the detail band of a view row, when rows have
    /// one and it is a data row; whether it did.
    pub fn toggle_detail(&mut self, row: usize, cx: &mut Context<Self>) -> bool {
        let Some(id) = self.row_id(row).filter(|_| self.details.rems.is_some()) else {
            return false;
        };
        let open = !self.is_detail_open(id);
        self.set_detail_open(id, open, cx);
        true
    }

    /// The rows' axis: every row `row_height` tall, and a row with its
    /// detail open taller by the band.
    pub(crate) fn row_axis(&mut self, row_height: f32, rem: f32) -> Axis {
        let mut axis = Axis::uniform(self.row_count(), row_height);
        let Some(rems) = self.details.rems else { return axis };
        let open: Vec<RowId> = self.details.open.iter().copied().collect();
        for id in open {
            if let Some(at) = self.row_position(id) {
                axis.set_size(at, row_height + rems * rem);
            }
        }
        axis
    }

    /// The rows a frame draws, each with its cells `row_height` tall,
    /// and notes where each open band goes, below the header.
    pub(crate) fn row_slots(
        &mut self,
        bands: &[Band; 3],
        axis: &Axis,
        (row_height, header): (f32, f32),
    ) -> Vec<(usize, f32, f32, bool)> {
        let rows: Vec<_> = bands.iter().flat_map(|band| slots(band, axis)).collect();
        let mut drawn = Vec::new();
        if self.details.rems.is_some() {
            for (row, y, height, _) in &rows {
                if *height > row_height
                    && let Some(id) = self.row_id(*row)
                {
                    drawn.push((id, y + row_height - header, height - row_height));
                }
            }
        }
        if self.details.drawn != drawn {
            self.details.drawn = drawn;
            self.details.moved = true;
        }
        rows.into_iter()
            .map(|(row, y, height, pinned)| (row, y, height.min(row_height), pinned))
            .collect()
    }
}

impl GridView {
    /// Draws each open detail band with this: the host's element for a
    /// row, by its ID, as tall as [`GridState::set_detail_rems`] says and
    /// as wide as the grid.
    pub fn set_detail(
        &mut self,
        render: impl Fn(RowId, &mut Window, &mut App) -> AnyElement + 'static,
    ) {
        self.detail = Some(Rc::new(render));
    }

    /// The bands the last frame left room for, each holding the host's
    /// element, under the header and clipped to the cells.
    pub(crate) fn detail_bands(
        &self,
        header: f32,
        window: &mut Window,
        cx: &mut App,
    ) -> Option<AnyElement> {
        let render = self.detail.clone()?;
        let drawn = self.state.read(cx).details.drawn.clone();
        if drawn.is_empty() {
            return None;
        }
        let bands = drawn.into_iter().map(|(id, top, height)| {
            div()
                .occlude()
                .absolute()
                .top(px(top))
                .left_0()
                .right_0()
                .h(px(height))
                .overflow_hidden()
                .child(render(id, window, cx))
        });
        Some(
            div()
                .absolute()
                .top(px(header))
                .left_0()
                .right_0()
                .bottom_0()
                .overflow_hidden()
                .children(bands)
                .into_any_element(),
        )
    }
}
