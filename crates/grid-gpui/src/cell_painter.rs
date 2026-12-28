// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Painters a crate registers for a column: what it draws in each
//! cell, what assistive technology hears and how wide it wants the
//! column, beside the built-in [`Painter`](crate::Painter)s.

use std::collections::HashMap;
use std::fmt;
use std::rc::Rc;

use grid_core::{ColumnId, Value};
use ui::{Bounds, Hsla, Pixels, Window};

use crate::state::GridState;

/// The theme's colors a painter draws with: a track or background
/// part and the ink over it, as the built-in bars use them.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct PainterColors {
    /// Behind what is drawn, such as a bar's track.
    pub track: Hsla,
    /// What is drawn, such as a bar's fill.
    pub ink: Hsla,
    /// The cell's text color.
    pub text: Hsla,
}

/// A painter of a column's cells, registered by a crate with
/// [`GridState::set_cell_painter`]. It reads the cell's value and the
/// colors given and only draws; it never changes the grid.
///
/// ```
/// use grid_core::Value;
/// use grid_gpui::{CellPainter, PainterColors};
/// use ui::{Bounds, Pixels, Window, fill};
///
/// /// A swatch filled with the ink when the value is yes.
/// struct Swatch;
///
/// impl CellPainter for Swatch {
///     fn paint(&self, value: &Value, area: Bounds<Pixels>, colors: PainterColors, window: &mut Window) {
///         let color = if *value == Value::Bool(true) { colors.ink } else { colors.track };
///         window.paint_quad(fill(area, color));
///     }
///     fn hides_text(&self) -> bool {
///         true
///     }
/// }
/// ```
pub trait CellPainter {
    /// Draws a cell holding `value` (never null) within `area`: the
    /// cell less its padding, as tall as a line of text, in the middle.
    fn paint(
        &self,
        value: &Value,
        area: Bounds<Pixels>,
        colors: PainterColors,
        window: &mut Window,
    );

    /// What assistive technology hears for the cell; the text the
    /// cell shows unless the painter says otherwise.
    fn spoken(&self, _value: &Value, shown: &str) -> String {
        shown.to_owned()
    }

    /// How wide the cell needs to be for all of it to show, apart from
    /// its padding, given its text's width, a line's height and the
    /// rem; its text's width unless the painter says otherwise.
    fn measure(&self, _value: &Value, text: Pixels, _line: Pixels, _rem: Pixels) -> Pixels {
        text
    }

    /// Whether the cell's text is left out, the drawing standing for it.
    fn hides_text(&self) -> bool {
        false
    }

    /// How tall the cell needs to be for all of it to show, apart from
    /// its padding, given its width less the padding and a line's
    /// height, when rows take automatic heights
    /// ([`GridState::set_auto_row_heights`]). `None`, the default, is one
    /// line. A painter that gives a height paints in the cell less its
    /// padding, whatever its height, rather than in one line.
    fn height(&self, _value: &Value, _width: Pixels, _line: Pixels) -> Option<Pixels> {
        None
    }
}

/// A registered painter, compared by identity.
#[derive(Clone)]
pub(crate) struct Custom(pub(crate) Rc<dyn CellPainter>);

impl fmt::Debug for Custom {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("Custom")
    }
}

impl PartialEq for Custom {
    fn eq(&self, other: &Self) -> bool {
        Rc::ptr_eq(&self.0, &other.0)
    }
}

/// The painters registered for columns, by column ID.
pub(crate) type Registered = HashMap<ColumnId, Rc<dyn CellPainter>>;

impl GridState {
    /// Paints a column's cells with a painter a crate provides, by
    /// column ID, in place of its built-in painter; `None` goes back
    /// to the built-in one. Null cells draw nothing.
    pub fn set_cell_painter(
        &mut self,
        column: ColumnId,
        painter: Option<Rc<dyn CellPainter>>,
        cx: &mut ui::Context<Self>,
    ) {
        match painter {
            Some(painter) => drop(self.cell_painters.insert(column, painter)),
            None => drop(self.cell_painters.remove(&column)),
        }
        cx.notify();
    }

    /// The painter a crate registered for a shown column, if any: for
    /// the column itself, else for its type.
    pub(crate) fn cell_painter(&self, column: usize) -> Option<Rc<dyn CellPainter>> {
        let spec = self.spec(column)?;
        self.cell_painters.get(&spec.id).cloned().or_else(|| self.type_cell_painter(spec))
    }
}
