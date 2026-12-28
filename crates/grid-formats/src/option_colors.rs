// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A color for each option of a choice column, by token: the type
//! parameter `colors`, one token per option in option order, joined
//! by `|`, as in `choice(colors=green|yellow|red)`. A dash leaves an
//! option in the plain pill color. The view turns each token into a
//! color of its theme, in light and dark alike.

use grid_core::{ColumnSpec, ColumnType};

use crate::type_param;

/// A color token an option's pill takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum OptionColor {
    /// The plain pill color: `gray`.
    Gray,
    /// `red`.
    Red,
    /// `yellow`.
    Yellow,
    /// `green`.
    Green,
    /// `cyan`.
    Cyan,
    /// `blue`.
    Blue,
    /// `magenta`.
    Magenta,
}

/// The tokens by name, in the order a menu lists them.
pub const OPTION_COLORS: [(&str, OptionColor); 7] = [
    ("gray", OptionColor::Gray),
    ("red", OptionColor::Red),
    ("yellow", OptionColor::Yellow),
    ("green", OptionColor::Green),
    ("cyan", OptionColor::Cyan),
    ("blue", OptionColor::Blue),
    ("magenta", OptionColor::Magenta),
];

fn token(name: &str) -> Option<OptionColor> {
    OPTION_COLORS.iter().find(|(known, _)| *known == name).map(|(_, color)| *color)
}

/// Each option's color, by option index, from the column's `colors`
/// parameter; `None` for an option given none (a dash, a name not
/// known, or past the list). Empty for a column that is not of
/// choices.
pub fn option_colors(spec: &ColumnSpec) -> Vec<Option<OptionColor>> {
    if !matches!(spec.ty, ColumnType::Choice | ColumnType::Choices) {
        return Vec::new();
    }
    let given = type_param(spec, "colors").unwrap_or("");
    let mut colors: Vec<Option<OptionColor>> = given.split('|').map(str::trim).map(token).collect();
    colors.resize(spec.choices.len(), None);
    colors
}

/// Why a column's option colors are refused, if they are: a token not
/// known, or more tokens than options.
pub fn check_option_colors(spec: &ColumnSpec) -> Result<(), String> {
    let Some(given) = type_param(spec, "colors") else { return Ok(()) };
    let tokens: Vec<&str> = given.split('|').map(str::trim).collect();
    if tokens.len() > spec.choices.len() {
        return Err(format!("{} option colors for {} options", tokens.len(), spec.choices.len()));
    }
    match tokens.iter().find(|name| **name != "-" && token(name).is_none()) {
        Some(bad) => Err(format!("{bad:?} is not an option color")),
        None => Ok(()),
    }
}
