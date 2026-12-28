// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Wrapped text and automatic row heights. A wrapped column's text
//! breaks onto as many lines as its width needs; with automatic heights
//! on, each row is measured when it first shows, in the frame, at most
//! [`MOST_MEASURED_A_FRAME`] a frame, and is as tall as its tallest
//! wrapped cell (or a painter's own height). Rows not measured yet keep
//! the density's height, the estimate, laid out by arithmetic. While
//! rows above the first row already shown settle, the view scrolls by
//! as much, so what was in view stays still.

use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use grid_core::{ColumnId, RowId};
use grid_layout::{GridLayout, Viewport};
use grid_query::{ViewResult, ViewRow};
use ui::{Context, ShapedLine, TextRun, Window, px};

use crate::row_heights::MOST_ROW_REMS;
use crate::state::GridState;

/// The most rows measured in one frame; the rest wait for the frames
/// that follow, at the estimate.
pub const MOST_MEASURED_A_FRAME: usize = 64;

/// The measured rows and where they are, for a result.
type Places = (Rc<ViewResult>, Vec<(usize, f32)>);

/// What decides a measure: the data's version, the wrapped columns'
/// widths and the line and padding, in pixels.
type Basis = (u64, Vec<(usize, u32)>, u32, u32);

/// The wrapped columns and the rows measured for them.
#[derive(Default)]
pub(crate) struct Wrapping {
    /// The columns whose text wraps, by ID.
    wrapped: HashSet<ColumnId>,
    /// Whether rows take the height their wrapped text needs.
    auto: bool,
    /// Each measured row's height, in pixels, by ID.
    measured: HashMap<RowId, f32>,
    /// What the measures were taken for; a change measures again.
    basis: Option<Basis>,
    /// The measured rows' places in the result they were found in.
    places: Option<Places>,
    /// Rows in view left for the next frame to measure.
    pub(crate) waiting: bool,
    /// Bumped whenever a measure changes.
    measures: u64,
}

impl GridState {
    /// Wraps a column's text onto as many lines as its width needs, or
    /// back onto one line; by column ID. Rows grow to fit it with
    /// [`set_auto_row_heights`](Self::set_auto_row_heights); without, the
    /// lines past a row's height are cut.
    pub fn set_column_wrap(&mut self, column: ColumnId, wrap: bool, cx: &mut Context<Self>) {
        let changed = match wrap {
            true => self.wrap.wrapped.insert(column),
            false => self.wrap.wrapped.remove(&column),
        };
        if changed {
            self.forget_measures();
            cx.notify();
        }
    }

    /// Whether a column's text wraps, by column ID.
    pub fn column_wraps(&self, column: &ColumnId) -> bool {
        self.wrap.wrapped.contains(column)
    }

    /// The columns whose text wraps, in no order.
    pub fn wrapped_columns(&self) -> Vec<ColumnId> {
        self.wrap.wrapped.iter().cloned().collect()
    }

    /// Turns automatic row heights on or off: each row as tall as its
    /// wrapped text needs, measured when it first shows.
    pub fn set_auto_row_heights(&mut self, auto: bool, cx: &mut Context<Self>) {
        if self.wrap.auto != auto {
            self.wrap.auto = auto;
            self.forget_measures();
            cx.notify();
        }
    }

    /// Whether rows take the height their wrapped text needs.
    pub fn auto_row_heights(&self) -> bool {
        self.wrap.auto
    }

    /// Puts back saved wrapping: the wrapped columns, those the table
    /// has, and whether rows take automatic heights.
    pub(crate) fn restore_wrapping(&mut self, wrapped: &[ColumnId], auto: bool) {
        let table = self.table();
        self.wrap.wrapped =
            wrapped.iter().filter(|id| table.column_index(id).is_some()).cloned().collect();
        self.wrap.auto = auto;
        self.forget_measures();
    }

    /// How many rows have been measured for the heights in use: only
    /// rows that have shown have an entry.
    pub fn measured_rows(&self) -> usize {
        self.wrap.measured.len()
    }

    /// Whether a shown column's text wraps.
    pub(crate) fn wraps(&self, column: usize) -> bool {
        !self.wrap.wrapped.is_empty()
            && self.spec(column).is_some_and(|spec| self.wrap.wrapped.contains(&spec.id))
    }

    fn forget_measures(&mut self) {
        self.wrap.measures += 1;
        self.wrap.measured.clear();
        self.wrap.places = None;
        self.wrap.basis = None;
    }

    /// The measured rows' heights by view position, in pixels, when rows
    /// take automatic heights.
    pub(crate) fn measured_places(&mut self) -> Vec<(usize, f32)> {
        if !self.wrap.auto || self.wrap.measured.is_empty() {
            return Vec::new();
        }
        if self.is_paged() {
            let measured: Vec<_> = self.wrap.measured.iter().map(|(id, h)| (*id, *h)).collect();
            return (measured.into_iter())
                .filter_map(|(id, height)| Some((self.row_position(id)?, height)))
                .collect();
        }
        let rows = self.result();
        if let Some((result, places)) = &self.wrap.places
            && Rc::ptr_eq(result, &rows)
        {
            return places.clone();
        }
        let measured = &self.wrap.measured;
        let places: Vec<_> = (rows.rows.iter().enumerate())
            .filter_map(|(at, row)| match row {
                ViewRow::Data { id, .. } => Some((at, *measured.get(id)?)),
                _ => None,
            })
            .collect();
        self.wrap.places = Some((rows, places.clone()));
        places
    }

    /// Notes a row measured at a view position.
    fn note_measure(&mut self, at: usize, id: RowId, height: f32) {
        self.wrap.measured.insert(id, height);
        if let Some((_, places)) = &mut self.wrap.places {
            match places.iter_mut().find(|(place, _)| *place == at) {
                Some(place) => place.1 = height,
                None => places.push((at, height)),
            }
        }
        self.wrap.measures += 1;
    }

    /// Bumped whenever a row is measured or the measures are forgotten.
    pub(crate) fn measures(&self) -> u64 {
        self.wrap.measures
    }
}

/// The left edge of each glyph of a shaped line, by byte index.
pub(crate) fn stops(line: &ShapedLine) -> Vec<(usize, f32)> {
    let mut stops: Vec<_> = (line.runs.iter())
        .flat_map(|run| run.glyphs.iter().map(|glyph| (glyph.index, f32::from(glyph.position.x))))
        .collect();
    stops.sort_by_key(|(index, _)| *index);
    stops
}

/// Where a shaped line breaks to fit `width`, by byte index.
pub(crate) fn breaks(line: &ShapedLine, width: f32) -> Vec<usize> {
    if f32::from(line.width) <= width {
        return Vec::new();
    }
    grid_layout::wrap_starts(&line.text, &stops(line), f32::from(line.width), width)
}

/// Measures the rows in view not measured yet, at most
/// [`MOST_MEASURED_A_FRAME`] of them, and scrolls by how much the rows
/// above the first one already measured grew, so the view stays still.
/// Whether any height changed, so the rows are laid out again.
pub(crate) fn measure(
    state: &mut GridState,
    layout: &GridLayout,
    viewport: &mut Viewport,
    window: &mut Window,
    (row_height, rem): (f32, f32),
) -> bool {
    state.wrap.waiting = false;
    if !state.wrap.auto || state.wrap.wrapped.is_empty() && state.cell_painters.is_empty() {
        return false;
    }
    let style = window.text_style();
    let (font, size) = (style.font(), style.font_size.to_pixels(window.rem_size()));
    let line = f32::from(window.line_height());
    let padding = state.row_padding_rems() * rem;
    // The columns in view that wrap or paint a height of their own.
    let columns: Vec<_> = (layout.visible_columns(viewport).iter())
        .flat_map(|band| crate::painted::slots(band, &layout.columns))
        .filter(|(column, ..)| state.wraps(*column) || state.cell_painter(*column).is_some())
        .map(|(column, _, width, _)| (column, width))
        .collect();
    let basis = (
        state.shown_version(),
        columns.iter().map(|(column, width)| (*column, width.to_bits())).collect(),
        line.to_bits(),
        padding.to_bits(),
    );
    if state.wrap.basis.as_ref().is_some_and(|held| held.0 != basis.0 || held.2 != basis.2) {
        state.forget_measures();
    } else if let Some(held) = &state.wrap.basis
        && held.1 != basis.1
    {
        // A width changed: the rows in view are measured again.
        state.wrap.measures += 1;
        state.wrap.measured.clear();
        state.wrap.places = None;
    }
    state.wrap.basis = Some(basis);
    let most = MOST_ROW_REMS * rem;
    let bands = layout.visible_rows(viewport);
    let mut left = MOST_MEASURED_A_FRAME;
    let (mut changed, mut settled_above, mut seen) = (false, 0.0f64, false);
    for (band, at) in
        bands.iter().enumerate().flat_map(|(n, b)| b.indices.clone().map(move |at| (n, at)))
    {
        let Some(id) = state.row_id(at).filter(|_| !state.is_group(at)) else { continue };
        if state.wrap.measured.contains_key(&id) {
            seen |= band == 1;
            continue;
        }
        if left == 0 {
            state.wrap.waiting = true;
            continue;
        }
        left -= 1;
        let mut tallest = row_height;
        for (column, width) in &columns {
            let inner = (width - 2.0 * padding).max(0.0);
            let needs = match state.cell_painter(*column) {
                Some(painter) => {
                    let value = state.cell_value(at, *column);
                    let value = value.filter(|value| *value != grid_core::Value::Null);
                    value
                        .and_then(|value| painter.height(&value, px(inner), px(line)))
                        .map(f32::from)
                }
                None => {
                    let text = state.cell_text(at, *column).replace(['\n', '\r'], " ");
                    let run = TextRun {
                        len: text.len(),
                        font: font.clone(),
                        color: style.color,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    let shaped = window.text_system().shape_line(text.into(), size, &[run], None);
                    Some((breaks(&shaped, inner).len() + 1) as f32 * line)
                }
            };
            if let Some(needs) = needs {
                tallest = tallest.max(needs + 2.0 * padding);
            }
        }
        let height = tallest.min(most.max(row_height));
        let before = layout.rows.size(at);
        state.note_measure(at, id, height);
        changed = true;
        // Rows of the scrolling band above the first one measured before
        // move what was in view by as much as they grew.
        if band == 1 && !seen {
            settled_above += f64::from(height - before);
        }
    }
    if seen && settled_above != 0.0 {
        let y = (viewport.scroll_y + settled_above).max(0.0);
        (viewport.scroll_y, state.scroll.1) = (y, y);
    }
    if state.wrap.waiting {
        window.request_animation_frame();
    }
    changed
}

/// The grid's layout for a frame of `width` pixels: the rows with every
/// height in use, the columns at their laid-out widths, the pins, and a
/// header of a row per level of column groups over any filter row.
pub(crate) fn lay_out(
    state: &mut GridState,
    (row_height, rem): (f32, f32),
    width: f32,
) -> GridLayout {
    crate::responsive::fold(state, width, rem);
    GridLayout {
        rows: state.row_axis(row_height, rem),
        columns: grid_layout::Axis::variable(
            (state.laid_widths(width / rem).iter()).map(|rems| rems * rem).collect(),
        ),
        row_pins: state.row_pins,
        column_pins: state.column_pins,
        header: row_height * state.header_rows() as f32,
    }
}
