// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rows of heights of their own, set by dragging a row's edge in the
//! column of row numbers, from the keyboard, or by the host. Heights
//! are held by row ID, so a height follows its row through a sort or a
//! filter, and only rows given one have an entry: the rest stay on the
//! uniform axis, laid out by arithmetic.

use std::collections::HashMap;
use std::rc::Rc;

use grid_core::RowId;
use grid_layout::Axis;
use grid_query::{ViewResult, ViewRow};
use ui::Context;

use crate::state::{GridEvent, GridState};

/// The tallest a row can be made, in rems.
pub const MOST_ROW_REMS: f32 = 40.0;

/// How much a key makes a row taller or shorter, in rems.
pub(crate) const ROW_STEP_REMS: f32 = 0.5;

/// The rows given heights and where they are, for a result and version.
type Places = (Rc<ViewResult>, u64, Vec<(usize, f32)>);

/// The heights rows were given.
#[derive(Default)]
pub(crate) struct RowHeights {
    /// Each row's height, in rems, by ID.
    set: HashMap<RowId, f32>,
    /// The height of every row without one of its own, in rems.
    every: Option<f32>,
    /// Bumped whenever a height changes.
    version: u64,
    /// The rows with a height and where they are, for the result and
    /// version they were found for, so a frame does not look again.
    places: Option<Places>,
    /// The height of each row laid out taller than the rest in the last
    /// frame, in pixels, by view position.
    pub(crate) tall: HashMap<usize, f32>,
    /// The other rows' height in the last frame, in pixels.
    base: f32,
    /// The last axis made, and what it was made from.
    axis: Option<(Stamp, Rc<ViewResult>, Axis)>,
}

/// What an axis of heights is made from: the versions of the heights
/// set and measured, the count of rows, and the base and row heights and
/// the rem, as bits.
type Stamp = (u64, u64, usize, [u32; 3]);

/// A height in rems that can be kept, or `None` for one that is not a
/// finite number above zero.
fn kept(rems: f32) -> Option<f32> {
    (rems.is_finite() && rems > 0.0).then(|| rems.min(MOST_ROW_REMS))
}

impl GridState {
    /// Gives the row with this ID a height of its own, in rems, or takes
    /// it away with `None`. A height that is not a finite number above
    /// zero changes nothing; one past [`MOST_ROW_REMS`] is cut there, and
    /// a row is never drawn shorter than the density's height. Held by
    /// the ID, so the height stays with its row through a sort.
    pub fn set_row_height(&mut self, id: RowId, rems: Option<f32>, cx: &mut Context<Self>) {
        let changed = match rems {
            None => self.row_heights.set.remove(&id).is_some(),
            Some(rems) => match kept(rems) {
                None => false,
                Some(rems) => self.row_heights.set.insert(id, rems) != Some(rems),
            },
        };
        if changed {
            self.row_heights.version += 1;
            cx.notify();
        }
    }

    /// The height the row with this ID was given, in rems.
    pub fn row_height(&self, id: RowId) -> Option<f32> {
        self.row_heights.set.get(&id).copied()
    }

    /// Gives every row without a height of its own this height, in rems,
    /// or takes it away with `None`; kept as one number, whatever the
    /// count of rows. Not a finite number above zero changes nothing.
    pub fn set_every_row_height(&mut self, rems: Option<f32>, cx: &mut Context<Self>) {
        let rems = match rems {
            None => None,
            Some(rems) => match kept(rems) {
                None => return,
                some => some,
            },
        };
        if self.row_heights.every != rems {
            self.row_heights.every = rems;
            self.row_heights.version += 1;
            cx.notify();
        }
    }

    /// The height every row without one of its own was given, in rems.
    pub fn every_row_height(&self) -> Option<f32> {
        self.row_heights.every
    }

    /// Takes away every height rows were given.
    pub fn clear_row_heights(&mut self, cx: &mut Context<Self>) {
        if self.row_heights.set.is_empty() && self.row_heights.every.is_none() {
            return;
        }
        self.row_heights.set.clear();
        self.row_heights.every = None;
        self.row_heights.version += 1;
        cx.notify();
    }

    /// The heights rows were given, by ID, in the order of the IDs: one
    /// entry per row given a height, however many rows there are.
    pub fn row_heights(&self) -> Vec<(RowId, f32)> {
        let mut heights: Vec<_> = self.row_heights.set.iter().map(|(id, h)| (*id, *h)).collect();
        heights.sort_unstable_by_key(|(id, _)| *id);
        heights
    }

    /// Puts back saved heights, as [`row_heights`](Self::row_heights)
    /// gave them; a height that is not a finite number above zero is
    /// left out.
    pub(crate) fn restore_row_heights(&mut self, heights: &[(RowId, f32)], every: Option<f32>) {
        self.row_heights.set =
            heights.iter().filter_map(|(id, rems)| Some((*id, kept(*rems)?))).collect();
        self.row_heights.every = every.and_then(kept);
        self.row_heights.version += 1;
    }

    /// The rows' axis without detail bands: every row `row_height`
    /// tall, or the height given every row, but those given a height of
    /// their own and those measured for wrapped text, all at least
    /// `row_height`. Kept while nothing it is made from changes.
    pub(crate) fn heights_axis(&mut self, row_height: f32, rem: f32) -> Axis {
        let base = self.row_heights.every.map_or(row_height, |rems| (rems * rem).max(row_height));
        let count = self.row_count();
        let result = (!self.is_paged()).then(|| self.result());
        let stamp = (
            self.row_heights.version,
            self.measures(),
            count,
            [base, row_height, rem].map(f32::to_bits),
        );
        if let (Some((held, rows, axis)), Some(result)) = (&self.row_heights.axis, &result)
            && *held == stamp
            && Rc::ptr_eq(rows, result)
        {
            self.row_heights.base = base;
            return axis.clone();
        }
        let mut tall: HashMap<usize, f32> = self.measured_places().into_iter().collect();
        tall.extend(self.height_places().into_iter().map(|(at, rems)| (at, rems * rem)));
        tall.retain(|_, height| {
            *height = height.max(row_height);
            *height != base
        });
        let mut axis = Axis::uniform(count, base);
        for (at, height) in &tall {
            axis.set_size(*at, *height);
        }
        self.row_heights.tall = tall;
        self.row_heights.base = base;
        self.row_heights.axis = result.map(|result| (stamp, result, axis.clone()));
        axis
    }

    /// The height of the rows without one of their own in the last
    /// frame, in pixels; `row_height` before one was laid out.
    pub(crate) fn base_height(&self, row_height: f32) -> f32 {
        match self.row_heights.base {
            base if base > 0.0 => base,
            _ => row_height,
        }
    }

    /// A row's cells' height in the last frame, in pixels: its own, or
    /// `base`, the rest's.
    pub(crate) fn cell_height(&self, row: usize, base: f32) -> f32 {
        self.row_heights.tall.get(&row).copied().unwrap_or(base)
    }

    /// The cells' heights the last frame laid out, for the frame.
    pub(crate) fn cell_heights(&self) -> (f32, HashMap<usize, f32>) {
        (self.row_heights.base, self.row_heights.tall.clone())
    }

    /// Where the rows with a height are in the view: over a table one
    /// pass over the rows, kept for the result; over a paged source
    /// among those loaded.
    fn height_places(&mut self) -> Vec<(usize, f32)> {
        if self.row_heights.set.is_empty() {
            self.row_heights.places = None;
            return Vec::new();
        }
        if self.is_paged() {
            self.row_heights.places = None;
            let set: Vec<_> = self.row_heights.set.iter().map(|(id, h)| (*id, *h)).collect();
            return (set.into_iter())
                .filter_map(|(id, rems)| Some((self.row_position(id)?, rems)))
                .collect();
        }
        let rows = self.result();
        let version = self.row_heights.version;
        if let Some((result, at, places)) = &self.row_heights.places
            && Rc::ptr_eq(result, &rows)
            && *at == version
        {
            return places.clone();
        }
        let set = &self.row_heights.set;
        let places: Vec<(usize, f32)> = (rows.rows.iter().enumerate())
            .filter_map(|(at, row)| match row {
                ViewRow::Data { id, .. } => Some((at, *set.get(id)?)),
                _ => None,
            })
            .collect();
        self.row_heights.places = Some((rows, version, places.clone()));
        places
    }

    /// The rows a change of height at a view row applies to: every
    /// selected row when the row is one of several selected, else the
    /// row alone. `None` for every row, when all are selected; empty
    /// for a row that has no ID or is a group row.
    pub(crate) fn height_targets(&mut self, row: usize) -> Option<Vec<RowId>> {
        let Some(id) = self.row_id(row).filter(|_| !self.is_group(row)) else {
            return Some(Vec::new());
        };
        let count = self.row_count();
        let ranges = &self.selection().ranges;
        let within = ranges.iter().any(|range| {
            let (top, bottom) = range.rows();
            (top..=bottom).contains(&row) && bottom > top
        });
        if !within {
            return Some(vec![id]);
        }
        if count > 1 && ranges.iter().any(|range| range.rows() == (0, count - 1)) {
            return None;
        }
        let mut rows = self.selected_rows();
        if !rows.contains(&id) {
            rows.push(id);
        }
        Some(rows)
    }

    /// Sets the height of the rows a change at a view row applies to,
    /// in rems, or takes their heights away with `None`.
    pub(crate) fn set_heights_at(&mut self, row: usize, rems: Option<f32>, cx: &mut Context<Self>) {
        match self.height_targets(row) {
            None => {
                self.row_heights.set.clear();
                self.set_every_row_height(rems, cx);
                self.row_heights.version += 1;
                cx.notify();
            }
            Some(ids) => {
                for id in ids {
                    self.set_row_height(id, rems, cx);
                }
            }
        }
    }

    /// Makes the active row, or the rows selected with it, taller or
    /// shorter by a step, from `height` pixels, and says how tall.
    pub(crate) fn step_row_height(
        &mut self,
        up: bool,
        (height, rem): (f32, f32),
        cx: &mut Context<Self>,
    ) {
        let row = self.selection().active.row;
        if self.row_id(row).is_none() || self.is_group(row) || rem <= 0.0 {
            return;
        }
        let least = self.details.row_height / rem;
        let step = if up { ROW_STEP_REMS } else { -ROW_STEP_REMS };
        let rems = (height / rem + step).clamp(least, MOST_ROW_REMS);
        let targets = self.height_targets(row);
        self.set_heights_at(row, Some(rems), cx);
        let pixels = (rems * rem).round();
        let rows = match targets {
            None => "Every row is".to_owned(),
            Some(ids) if ids.len() > 1 => format!("{} rows are", ids.len()),
            Some(_) => format!("Row {} is", row.saturating_add(1)),
        };
        cx.emit(GridEvent::Notice(format!("{rows} {pixels} pixels tall")));
    }
}
