// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How a column takes its width: a starting width, a share of the
//! free space, and bounds. Widths are in rems, so they follow the root
//! font size; densities do not change them.

use serde::{Deserialize, Serialize};

/// The narrowest any column can be, in rems.
pub const MIN_WIDTH_REMS: f32 = 2.0;
/// The widest any column can be, in rems.
pub const MAX_WIDTH_REMS: f32 = 500.0;
/// A column's starting width when nothing says otherwise, in rems.
pub const DEFAULT_WIDTH_REMS: f32 = 10.0;

/// How a column takes its width: fixed, flexible (a share of the free
/// width) or fitted to its text, within a minimum and a maximum. Every
/// field is optional; a column with none set is fixed at the grid's
/// starting width, whatever its type.
///
/// ```
/// use grid_core::{ColumnSizing, ColumnSpec, ColumnType};
///
/// let spec = ColumnSpec::new("note", "Note", ColumnType::Text).flex(2.0).min_width(6.0);
/// assert_eq!(spec.sizing.flex_factor(), Some(2.0));
/// assert_eq!(spec.sizing.bounds(), (6.0, 500.0));
/// // A maximum below the minimum gives way to it.
/// let odd = ColumnSizing { min: Some(8.0), max: Some(4.0), ..ColumnSizing::default() };
/// assert_eq!(odd.bounds(), (8.0, 8.0));
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct ColumnSizing {
    /// The starting width, in rems; `None` is the grid's default.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub width: Option<f32>,
    /// A share of the width the fixed columns leave, in proportion to
    /// the other flexible columns' factors. `None`, zero, a negative
    /// factor or one that is not a number makes the column fixed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub flex: Option<f32>,
    /// The narrowest the column can be, in rems.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub min: Option<f32>,
    /// The widest the column can be, in rems.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max: Option<f32>,
    /// Whether the column is fitted to its text (its title and the
    /// rows in view) when first shown, within its bounds. A width
    /// saved in the view's state is kept instead.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fit: bool,
}

impl ColumnSizing {
    /// Whether nothing is set, so it need not be saved.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// The column's narrowest and widest, in rems, within what any
    /// column can be. A bound that is not a number is left out, and a
    /// maximum below the minimum gives way to the minimum.
    pub fn bounds(&self) -> (f32, f32) {
        let bound = |value: Option<f32>, otherwise: f32| {
            value
                .filter(|value| value.is_finite())
                .map_or(otherwise, |value| value.clamp(MIN_WIDTH_REMS, MAX_WIDTH_REMS))
        };
        let min = bound(self.min, MIN_WIDTH_REMS);
        (min, bound(self.max, MAX_WIDTH_REMS).max(min))
    }

    /// Clamps a width to the column's bounds; one that is not a number
    /// is `None`.
    pub fn clamp(&self, rems: f32) -> Option<f32> {
        let (min, max) = self.bounds();
        rems.is_finite().then(|| rems.clamp(min, max))
    }

    /// The starting width, in rems, within the bounds: the width set,
    /// else [`DEFAULT_WIDTH_REMS`].
    pub fn start(&self) -> f32 {
        self.start_or(DEFAULT_WIDTH_REMS)
    }

    /// The starting width, in rems, within the bounds: the width set,
    /// else `default`.
    pub fn start_or(&self, default: f32) -> f32 {
        let (min, max) = self.bounds();
        let default = if default.is_finite() { default } else { DEFAULT_WIDTH_REMS };
        self.width.filter(|width| width.is_finite()).unwrap_or(default).clamp(min, max)
    }

    /// The flex factor, when the column is flexible.
    pub fn flex_factor(&self) -> Option<f32> {
        flex_factor(self.flex)
    }
}

/// The width, in rems, a column of a type starts at when it sets
/// none: narrow for yes-or-no, numbers and dates, wider for date-times,
/// lists and structured values, [`DEFAULT_WIDTH_REMS`] for text and
/// anything else.
pub fn type_width(ty: &crate::ColumnType) -> f32 {
    use crate::ColumnType as T;
    match ty {
        T::Bool => 5.0,
        T::Int | T::Float | T::Decimal | T::Date | T::Duration => 8.0,
        T::DateTime | T::Choices => 12.0,
        T::Json => 14.0,
        _ => DEFAULT_WIDTH_REMS,
    }
}

/// A flex factor that makes a column flexible: finite and above zero.
pub fn flex_factor(flex: Option<f32>) -> Option<f32> {
    flex.filter(|flex| flex.is_finite() && *flex > 0.0)
}
