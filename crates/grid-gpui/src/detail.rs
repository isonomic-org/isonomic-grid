// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Master and detail: a band under a row that the host fills with an
//! element of its own, opened and closed by the row's ID. The band
//! makes its row taller; the row's cells keep their height above it.

use std::collections::HashSet;
use std::rc::Rc;

use grid_core::RowId;
use grid_layout::{Axis, Band, GridLayout};
use ui::{
    AnyElement, App, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, Window, div, px,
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
    /// A row's height without its band, in pixels, as last laid out.
    pub(crate) row_height: f32,
    /// Bumped whenever a band opens or closes.
    version: u64,
    /// The open rows' places, for the result and version they were
    /// found for, so a frame does not look for them again.
    places: Option<(Rc<grid_query::ViewResult>, u64, Vec<usize>)>,
    /// The result the last frame's cells were drawn from, held so a
    /// new one is never taken for it, and a count bumped for each new
    /// one.
    drawn_result: Option<(Rc<grid_query::ViewResult>, u64)>,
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

    /// Whether rows have a band to open: the host's detail, or the
    /// columns folded away on a narrow grid.
    pub(crate) fn has_bands(&self) -> bool {
        self.details.rems.is_some() || self.folded_rems(1.0).is_some()
    }

    /// How tall an open band is, in rems, for rows `line` rems tall:
    /// the host's height, or a line per folded column.
    fn band_rems(&self, line: f32) -> Option<f32> {
        self.details.rems.or_else(|| self.folded_rems(line))
    }

    /// Opens or closes the detail band of the row with this ID. Held by
    /// the ID, so it stays with the row through sorting and filtering.
    pub fn set_detail_open(&mut self, id: RowId, open: bool, cx: &mut Context<Self>) {
        let changed =
            if open { self.details.open.insert(id) } else { self.details.open.remove(&id) };
        if changed {
            self.details.version += 1;
            cx.notify();
        }
    }

    /// A count that changes whenever the result does: the result is
    /// held, so a new one never sits where it was.
    pub(crate) fn result_generation(&mut self, result: Rc<grid_query::ViewResult>) -> u64 {
        match &mut self.details.drawn_result {
            Some((held, _)) if Rc::ptr_eq(held, &result) => {}
            Some((held, generation)) => (*held, *generation) = (result, *generation + 1),
            None => self.details.drawn_result = Some((result, 1)),
        }
        self.details.drawn_result.as_ref().map_or(0, |(_, generation)| *generation)
    }

    /// Lets go of the result held for the cells, as over a paged
    /// source, which has none; the count is 0 then.
    pub(crate) fn forget_drawn_result(&mut self) -> u64 {
        self.details.drawn_result = None;
        0
    }

    /// Bumped whenever a band opens or closes.
    pub(crate) fn details_version(&self) -> u64 {
        self.details.version
    }

    /// What assistive technology calls a row's details region: the
    /// row's first shown cell, as it reads.
    pub(crate) fn detail_label(&mut self, row: usize) -> String {
        let write = self.shown_writer(0);
        let text = self.text_as(row, 0, &write);
        match text.trim() {
            "" => format!("Details of row {}", row + 1),
            text => format!("Details of {text}"),
        }
    }

    /// Whether the row with this ID has its detail band open.
    pub fn is_detail_open(&self, id: RowId) -> bool {
        self.details.open.contains(&id)
    }

    /// Opens or closes the detail band of a view row, when rows have
    /// one and it is a data row that is not pinned; whether it did.
    pub fn toggle_detail(&mut self, row: usize, cx: &mut Context<Self>) -> bool {
        if !self.can_show_detail(row) {
            return false;
        }
        let Some(id) = self.row_id(row) else { return false };
        let open = !self.is_detail_open(id);
        self.set_detail_open(id, open, cx);
        true
    }

    /// The rows' axis: every row `row_height` tall but those given a
    /// height ([`crate::row_heights`]), and a row with its detail open
    /// taller by the band.
    pub(crate) fn row_axis(&mut self, row_height: f32, rem: f32) -> Axis {
        self.details.row_height = row_height;
        let mut axis = self.heights_axis(row_height, rem);
        let base = self.base_height(row_height);
        let band = self.band_rems(row_height / rem.max(1.0));
        let Some(rems) = band.filter(|_| !self.details.open.is_empty()) else {
            // Nothing open: no result is held for it.
            self.details.places = None;
            return axis;
        };
        // Rows deleted for good have no band to keep.
        if !self.is_paged() {
            let table = self.table();
            let gone: Vec<RowId> = self
                .details
                .open
                .iter()
                .copied()
                .filter(|id| table.row_of(*id).is_none())
                .collect();
            for id in gone {
                self.details.open.remove(&id);
                self.details.version += 1;
            }
        }
        // A pinned row shows no band, so it is not made taller.
        let count = axis.count();
        let lead = self.row_pins.leading.min(count);
        let tail = count - self.row_pins.trailing.min(count - lead);
        for at in self.open_positions().into_iter().filter(|at| (lead..tail).contains(at)) {
            axis.set_size(at, self.cell_height(at, base) + rems * rem);
        }
        axis
    }

    /// Where the rows with their band open are in the view: over a table
    /// one pass over the rows, over a paged source among those loaded.
    fn open_positions(&mut self) -> Vec<usize> {
        let open: Vec<RowId> = self.details.open.iter().copied().collect();
        if self.is_paged() {
            self.details.places = None;
            return open.into_iter().filter_map(|id| self.row_position(id)).collect();
        }
        let rows = self.result();
        let version = self.details.version;
        // The result is held with the places, so a new one is never
        // taken for it.
        if let Some((result, at, places)) = &self.details.places
            && Rc::ptr_eq(result, &rows)
            && *at == version
        {
            return places.clone();
        }
        let wanted = &self.details.open;
        let places: Vec<usize> = (rows.rows.iter().enumerate())
            .filter_map(|(at, row)| match row {
                grid_query::ViewRow::Data { id, .. } if wanted.contains(id) => Some(at),
                _ => None,
            })
            .collect();
        self.details.places = Some((rows.clone(), version, places.clone()));
        places
    }

    /// The rows a frame draws, each with its cells as tall as the row
    /// without its band, and notes where each open band goes, below the
    /// header.
    pub(crate) fn row_slots(
        &mut self,
        bands: &[Band; 3],
        axis: &Axis,
        (row_height, header): (f32, f32),
    ) -> Vec<(usize, f32, f32, bool)> {
        let rows: Vec<_> = bands.iter().flat_map(|band| slots(band, axis)).collect();
        let base = self.base_height(row_height);
        let mut drawn = Vec::new();
        if self.has_bands() {
            for (row, y, height, pinned) in &rows {
                let cells = self.cell_height(*row, base);
                if *height > cells
                    && !*pinned
                    && let Some(id) = self.row_id(*row)
                {
                    drawn.push((id, y + cells - header, height - cells));
                }
            }
        }
        if self.details.drawn != drawn {
            self.details.drawn = drawn;
            self.details.moved = true;
        }
        rows.into_iter()
            .map(|(row, y, height, pinned)| {
                (row, y, height.min(self.cell_height(row, base)), pinned)
            })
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
        let render = self.detail.clone().or_else(|| self.folded_detail(cx))?;
        if self.state.read(cx).details.drawn.is_empty() {
            return None;
        }
        // Where the bands are now: the rows laid out as they are, at the
        // scroll as it is, in the last frame's viewport, so a band moves
        // with its row in the same frame, through a scroll or a row
        // added or deleted above it.
        let (Some(layout), Some(view), row_height) = ({
            let frame = self.frame.borrow();
            (frame.layout.clone(), frame.viewport, frame.row_height)
        }) else {
            return None;
        };
        let rem = f32::from(window.rem_size());
        let (layout, drawn) = self.state.update(cx, |state, _| {
            let rows = state.row_axis(row_height, rem);
            let layout = GridLayout { rows, row_pins: state.row_pins, ..layout };
            let view = grid_layout::Viewport { scroll_y: state.scroll.1, ..view };
            let shown = layout.visible_rows(&view);
            let base = state.base_height(row_height);
            let drawn: Vec<_> = (slots(&shown[1], &layout.rows).into_iter())
                .filter_map(|(row, y, height, _)| {
                    let cells = state.cell_height(row, base);
                    if height <= cells {
                        return None;
                    }
                    let label = state.detail_label(row);
                    Some((state.row_id(row)?, y + cells - header, height - cells, label))
                })
                .collect();
            (layout, drawn)
        });
        // The bands of scrolling rows stay between the pinned rows.
        let (lead, tail) = {
            let pins = layout.row_pins;
            let count = layout.rows.count();
            let lead = layout.rows.offset(pins.leading.min(count)) as f32;
            let from = count.saturating_sub(pins.trailing);
            let tail = (layout.rows.total() - layout.rows.offset(from)) as f32;
            (lead, tail.min(view.height))
        };
        let bands = drawn.into_iter().map(|(id, top, height, label)| {
            // The host's element is the row's details region to
            // assistive technology, named for its row.
            div()
                .id(("grid-detail", id.0))
                .role(ui::a11y::Role::Region)
                .aria_label(label)
                .block_mouse_except_scroll()
                .absolute()
                .top(px(top - lead))
                .left_0()
                .right_0()
                .h(px(height))
                .overflow_hidden()
                .child(render(id, window, cx))
        });
        Some(
            div()
                .absolute()
                .top(px(header + lead))
                .left_0()
                .right_0()
                .bottom(px(tail))
                .overflow_hidden()
                .children(bands)
                .into_any_element(),
        )
    }
}
