// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Column widths: each column's bounds and flex factor, the flexible
//! columns' shares of the grid's width, and fitting every column to it.
//! Widths are in rems; positions count the columns shown.

use std::collections::{BTreeMap, HashSet};

use grid_core::{ColumnId, ColumnSizing, flex_factor};
use grid_layout::{Track, fit_widths, flex_widths};
use ui::{Context, Window};

use crate::state::{GridEvent, GridState};
use crate::view::GridView;

/// What the grid holds of its columns' sizing beyond their widths.
#[derive(Clone, Debug, Default)]
pub(crate) struct Sizing {
    /// Flex factors set for columns over their declarations; zero makes
    /// a column declared flexible fixed.
    pub(crate) flex: BTreeMap<ColumnId, f32>,
    /// Whether the columns are fitted to the grid's width again each
    /// time it changes.
    pub(crate) fit_width: bool,
    /// The width the columns were last laid out in, in rems.
    pub(crate) available: Option<f32>,
    /// The width the columns were last fitted to, in rems.
    pub(crate) fitted: Option<f32>,
    /// Columns declared to fit their text that have been fitted, or
    /// whose width came from a saved view.
    pub(crate) fitted_text: HashSet<ColumnId>,
}

impl GridState {
    /// How a shown column takes its width, as its declaration says.
    pub fn column_sizing(&self, column: usize) -> ColumnSizing {
        self.spec(column).map(|spec| spec.sizing).unwrap_or_default()
    }

    /// A shown column's narrowest and widest, in rems.
    pub fn width_bounds(&self, column: usize) -> (f32, f32) {
        self.column_sizing(column).bounds()
    }

    /// A shown column's flex factor when it shares the free width:
    /// the one set with [`set_flex`](Self::set_flex), else its
    /// declaration's.
    pub fn flex(&self, column: usize) -> Option<f32> {
        let spec = self.spec(column)?;
        match self.sizing.flex.get(&spec.id) {
            Some(set) => flex_factor(Some(*set)),
            None => spec.sizing.flex_factor(),
        }
    }

    /// Makes a shown column flexible with this factor, or fixed at the
    /// width it has with `None`. A factor that is not a number or not
    /// above zero makes it fixed.
    pub fn set_flex(&mut self, column: usize, factor: Option<f32>, cx: &mut Context<Self>) {
        let Some(id) = self.spec(column).map(|spec| spec.id.clone()) else { return };
        let factor = flex_factor(factor).unwrap_or(0.0);
        if self.sizing.flex.insert(id, factor) != Some(factor) {
            cx.emit(GridEvent::ColumnsChanged);
            cx.notify();
        }
    }

    /// Sets a shown column's width in rems, within its bounds (never
    /// under 2 rems nor over 500). A flexible column becomes fixed at
    /// that width. Unknown columns and widths that are not numbers are
    /// ignored.
    pub fn set_width(&mut self, column: usize, rems: f32, cx: &mut Context<Self>) {
        let Some(rems) = self.column_sizing(column).clamp(rems) else { return };
        if column >= self.widths.len() {
            return;
        }
        let mut changed = false;
        if self.flex(column).is_some()
            && let Some(id) = self.spec(column).map(|spec| spec.id.clone())
        {
            self.sizing.flex.insert(id, 0.0);
            changed = true;
        }
        if self.widths[column] != rems {
            self.widths[column] = rems;
            changed = true;
        }
        if changed {
            cx.emit(GridEvent::ColumnsChanged);
            cx.notify();
        }
    }

    /// A column's starting width, by its index in the table.
    pub(crate) fn start_width(&self, index: usize) -> f32 {
        self.table().specs().get(index).map_or(crate::state::COLUMN_REMS, |s| s.sizing.start())
    }

    /// Whether the columns are fitted to the grid's width each time it
    /// changes.
    pub fn fits_width(&self) -> bool {
        self.sizing.fit_width
    }

    /// Keeps the columns fitted to the grid's width as it changes, or
    /// stops. Turning it on fits them in the next frame.
    pub fn set_fit_width(&mut self, on: bool, cx: &mut Context<Self>) {
        if self.sizing.fit_width != on {
            self.sizing.fit_width = on;
            self.sizing.fitted = None;
            cx.emit(GridEvent::ColumnsChanged);
            cx.notify();
        }
    }

    /// The width the columns were last laid out in, in rems; `None`
    /// before the first frame.
    pub fn available_width(&self) -> Option<f32> {
        self.sizing.available
    }

    /// Stretches or shrinks the shown columns, pinned ones included,
    /// so together they are as wide as the grid was in the last frame:
    /// each keeps its share of the total, within its bounds. When the
    /// minimums are wider than the grid the columns are at their
    /// minimums and the grid scrolls; when every column is at its
    /// maximum the rest is left empty. Before the first frame, or in a
    /// grid with no width, nothing changes. Flexible columns stay
    /// flexible.
    pub fn fit_to_width(&mut self, cx: &mut Context<Self>) {
        let Some(available) = self.sizing.available else { return };
        if self.fit_now(available) {
            cx.emit(GridEvent::ColumnsChanged);
        }
        cx.notify();
    }

    fn fit_now(&mut self, available: f32) -> bool {
        self.sizing.fitted = Some(available);
        if !available.is_finite() || available <= 0.0 {
            return false;
        }
        let tracks: Vec<Track> = (0..self.widths.len())
            .map(|column| {
                let (min, max) = self.width_bounds(column);
                Track::fixed(self.widths[column], min, max)
            })
            .collect();
        let widths = fit_widths(&tracks, available);
        let changed = widths != self.widths;
        self.widths = widths;
        changed
    }

    /// The widths to lay the columns out with in `available` rems:
    /// fitted again first when the grid keeps them fitted and the
    /// width changed, then the flexible columns' shares of what the
    /// fixed ones leave. Flexible columns' widths are kept, so
    /// [`widths`](Self::widths) says what was drawn.
    pub(crate) fn laid_widths(&mut self, available: f32) -> &[f32] {
        let available = if available.is_finite() { available.max(0.0) } else { 0.0 };
        self.sizing.available = Some(available);
        if self.sizing.fit_width && self.sizing.fitted != Some(available) {
            self.fit_now(available);
        }
        let flexible: Vec<Option<f32>> = (0..self.widths.len()).map(|c| self.flex(c)).collect();
        if flexible.iter().any(Option::is_some) {
            let tracks: Vec<Track> = (flexible.iter().enumerate())
                .map(|(column, flex)| {
                    let (min, max) = self.width_bounds(column);
                    match flex {
                        Some(flex) => Track::flexible(*flex, min, max),
                        None => Track::fixed(self.widths[column], min, max),
                    }
                })
                .collect();
            self.widths = flex_widths(&tracks, available);
        }
        &self.widths
    }
}

impl GridView {
    /// Fits each shown column declared to fit its text the first time
    /// it is shown, once the grid has drawn and knows its font.
    pub(crate) fn fit_declared(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let due: Vec<usize> = self.state.update(cx, |state, _| {
            (0..state.column_count())
                .filter(|column| {
                    let Some(spec) = state.spec(*column) else { return false };
                    spec.sizing.fit && !state.sizing.fitted_text.contains(&spec.id)
                })
                .collect()
        });
        if due.is_empty() {
            return;
        }
        if self.frame.borrow().lines.face().is_none() {
            // Not drawn yet: try again in the next frame.
            window.request_animation_frame();
            return;
        }
        for column in due {
            self.fit_column(column, window, cx);
            self.state.update(cx, |state, _| {
                if let Some(id) = state.spec(column).map(|spec| spec.id.clone()) {
                    state.sizing.fitted_text.insert(id);
                }
            });
        }
    }
}
