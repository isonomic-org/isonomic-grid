// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The parts of a painted cell the pointer acts on: a yes-or-no
//! cell's box, and a link's text while the command key is held (when
//! a press opens it), take the pointing hand and a hover wash. And
//! how wide each painter wants its column when the column is fitted.

use grid_core::Value;
use grid_interact::Cell;
use grid_layout::Hit;
use ui::{Bounds, Context, MouseMoveEvent, Pixels, TextRun, Window, point, px, size};

use crate::element::PADDING_REMS;
use crate::painters::Painter;
use crate::view::GridView;

/// Room left beside the widest text when a column is fitted, in rems.
const FIT_SLACK_REMS: f32 = 0.25;
/// How wide a bar or a line of numbers is drawn in a fitted column,
/// in rems, apart from the cell's padding.
pub const ART_FIT_REMS: f32 = 6.0;

impl Painter {
    /// How wide, in pixels, a cell painted this way needs to be for
    /// all of it to show, apart from the cell's padding: a box is as
    /// wide as a line is tall, a bar or a line of numbers takes
    /// [`ART_FIT_REMS`], pills take their text and the room around
    /// the first and last, and the rest their text.
    pub fn measure(self, text: Pixels, line: Pixels, rem: Pixels) -> Pixels {
        match self {
            Self::Check => line,
            Self::Progress | Self::Sparkline | Self::Rating => rem * ART_FIT_REMS,
            Self::Person | Self::File | Self::Image => text + line + rem * PADDING_REMS / 2.,
            Self::Pills if text > px(0.) => text + rem * PADDING_REMS,
            _ => text,
        }
    }
}

impl GridView {
    /// Notes the part of a painted cell under the pointer: the box of
    /// a yes-or-no cell, or the text of a link while the command key
    /// is held.
    pub(crate) fn follow_part(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (at, command) = (event.position, event.modifiers.secondary(cx));
        let part = match self.hovered {
            _ if self.over_edge || self.over_check.is_some() => None,
            Hit::Cell { row, column } => {
                let boxed = self.state.update(cx, |state, _| {
                    !state.is_group(row) && state.is_check(column) && state.row_id(row).is_some()
                });
                let on = match boxed {
                    true => self.on_check_box(row, column, at, window),
                    false if command => {
                        self.link_at(row, column, window, cx).is_some_and(|it| it.contains(&at))
                    }
                    false => false,
                };
                on.then_some(Cell { row, column })
            }
            _ => None,
        };
        let link = match self.hovered {
            _ if self.over_edge => None,
            Hit::Cell { row, column } => self.link_part(row, column, at, window, cx),
            _ => None,
        };
        let star = match self.hovered {
            _ if self.over_edge => None,
            Hit::Cell { row, column } => {
                self.star_at(row, column, at, window, cx).map(|star| (Cell { row, column }, star))
            }
            _ => None,
        };
        if part != self.over_part || link != self.over_link || star != self.over_star {
            self.over_part = part;
            self.over_link = link;
            self.over_star = star;
            cx.notify();
        }
    }

    /// Where a link's text was drawn in a cell, as last laid out;
    /// `None` for a cell outside a column of links, or empty.
    pub(crate) fn link_at(
        &self,
        row: usize,
        column: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        let text = self.state.update(cx, |state, _| {
            let link = state.is_link(column) && !state.is_group(row);
            link.then(|| state.cell_text(row, column)).filter(|text| !text.is_empty())
        })?;
        let cell = self.cell_bounds(row, column)?;
        let width = self.text_width(&text, window)?;
        let padding = window.rem_size() * PADDING_REMS;
        let room = (cell.size.width - padding * 2.).max(px(0.));
        let line = window.line_height();
        let top = ((cell.size.height - line) / 2.).max(px(0.));
        Some(Bounds::new(cell.origin + point(padding, top), size(width.min(room), line)))
    }

    /// The width of a line of text in the grid's face; `None` before
    /// the grid has drawn.
    fn text_width(&self, text: &str, window: &mut Window) -> Option<Pixels> {
        let face = self.frame.borrow().lines.face().cloned()?;
        let run = TextRun {
            len: text.len(),
            font: face.font.clone(),
            color: face.text,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        let line = window.text_system().shape_line(text.to_owned().into(), face.size, &[run], None);
        Some(line.width)
    }

    /// Sizes a column to the widest thing it shows now, its title
    /// included: text, or what the column's painter draws instead.
    pub(crate) fn fit_column(
        &mut self,
        column: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows = self.visible_rows();
        let (title, cells, painter, custom) = self.state.update(cx, |state, _| {
            let cells: Vec<(String, Option<Value>)> = rows
                .map(|row| (state.cell_text(row, column), state.cell_value(row, column)))
                .collect();
            (state.header_text(column), cells, state.painter(column), state.cell_painter(column))
        });
        let (line, rem) = (window.line_height(), window.rem_size());
        let Some(mut widest) = self.text_width(&title, window) else { return };
        for (text, value) in &cells {
            let width = self.text_width(text, window).unwrap_or_default();
            let wants = match (&custom, value) {
                (Some(custom), Some(value)) if *value != Value::Null => {
                    custom.measure(value, width, line, rem)
                }
                _ if text.is_empty() => continue,
                _ => painter.measure(width, line, rem),
            };
            widest = widest.max(wants);
        }
        let rems = f32::from(widest) / f32::from(rem) + PADDING_REMS * 2.0 + FIT_SLACK_REMS;
        self.state.update(cx, |state, cx| state.set_width(column, rems, cx));
    }
}
