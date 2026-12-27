// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rich display types: ratings, progress, people, files and
//! images. Each is a built-in type of the registry over a stored
//! type, with the text it is copied and exported as, the text a cell
//! shows and the text assistive technology hears; the view paints
//! stars, bars, avatars, file icons and thumbnails for them.

use grid_core::{ColumnSpec, Value};

use crate::{ParseError, format_value, parse_value, type_param};

/// A rating: a whole number of stars from 0 to the type parameter
/// `max` (5 unless it says, at most [`MAX_STARS`]), held as an
/// integer, a number or a decimal.
pub const RATING_TYPE: &str = "rating";
/// Progress: a share from 0 to 1, shown as a bar and a percentage,
/// held as a number, a decimal or an integer. The bar clamps; the
/// value stays as stored. The bare parameter `label` shows the
/// percentage beside the bar.
pub const PROGRESS_TYPE: &str = "progress";
/// A person, held as text: their name, optionally followed by an
/// address in angle brackets, "Ada Lovelace <ada@example.org>".
pub const PERSON_TYPE: &str = "person";
/// A file, held as text: its path or address; the cell shows its name.
pub const FILE_TYPE: &str = "file";
/// An image, held as text: its address; the host loads it, and the
/// cell shows a thumbnail and its name.
pub const IMAGE_TYPE: &str = "image";

/// The most stars a rating takes.
pub const MAX_STARS: u32 = 10;

/// The most stars a rating column shows: its `max` parameter, 5
/// unless it says, from 1 to [`MAX_STARS`].
pub fn rating_max(spec: &ColumnSpec) -> u32 {
    type_param(spec, "max").and_then(|max| max.parse().ok()).unwrap_or(5).clamp(1, MAX_STARS)
}

fn number(value: &Value) -> Option<f64> {
    match value {
        Value::Int(n) => Some(*n as f64),
        Value::Float(f) if f.is_finite() => Some(*f),
        Value::Decimal(d) => Some(d.to_f64()),
        _ => None,
    }
}

/// How many stars a rating value fills: rounded half away from zero
/// to a whole star, then clamped from 0 to the column's most; `None`
/// for a value that is not a number.
pub fn stars(value: &Value, spec: &ColumnSpec) -> Option<u32> {
    let n = number(value)?;
    Some(n.round().clamp(0.0, f64::from(rating_max(spec))) as u32)
}

/// A rating as a cell shows it: "4 of 5".
pub fn display_rating(value: &Value, spec: &ColumnSpec) -> String {
    match stars(value, spec) {
        Some(stars) => format!("{stars} of {}", rating_max(spec)),
        None => format_value(value, spec),
    }
}

/// Reads a rating: a number from 0 to the column's most, or text it
/// shows, "4 of 5". A number past the most, or below zero, is refused.
pub fn parse_rating(text: &str, spec: &ColumnSpec) -> Result<Value, ParseError> {
    let trimmed = text.trim();
    let number = trimmed.split_once(" of ").map_or(trimmed, |(stars, _)| stars.trim());
    let value = parse_value(number, spec)?;
    let refused = || ParseError { expected: spec.ty, text: text.to_owned() };
    match self::number(&value) {
        None if value.is_null() => Ok(value),
        Some(n) if (0.0..=f64::from(rating_max(spec))).contains(&n) => Ok(value),
        _ => Err(refused()),
    }
}

/// What assistive technology hears for a rating: "4 of 5 stars".
pub fn spoken_rating(value: &Value, spec: &ColumnSpec) -> String {
    match stars(value, spec) {
        Some(1) => format!("1 of {} stars", rating_max(spec)),
        Some(stars) => format!("{stars} of {} stars", rating_max(spec)),
        None => format_value(value, spec),
    }
}

/// A person's name: the text before an address in angle brackets.
pub fn person_name(text: &str) -> &str {
    text.split_once('<').map_or(text, |(name, _)| name).trim()
}

/// A person's initials from their name: the first letter of the first
/// and last words, in capitals; one letter for one word; nothing for
/// no name.
pub fn initials(name: &str) -> String {
    let words: Vec<&str> = person_name(name).split_whitespace().collect();
    let first = |word: &&str| word.chars().next();
    let mut out: String = words.first().and_then(first).into_iter().collect();
    if words.len() > 1 {
        out.extend(words.last().and_then(first));
    }
    out.to_uppercase()
}

/// A person as a cell shows them: their name.
pub fn display_person(value: &Value, spec: &ColumnSpec) -> String {
    match value {
        Value::Text(text) => person_name(text).to_owned(),
        _ => format_value(value, spec),
    }
}

/// A file's name from its path or address: after the last slash or
/// backslash, before any query or fragment; the whole text when that
/// leaves nothing.
pub fn file_name(text: &str) -> &str {
    let text = text.trim();
    let path = text.split(['?', '#']).next().unwrap_or(text);
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    if name.is_empty() { text } else { name }
}

/// A file's extension, in lower case, from its name: "pdf" for
/// "Report.PDF"; empty for none.
pub fn file_extension(text: &str) -> String {
    match file_name(text).rsplit_once('.') {
        Some((stem, extension)) if !stem.is_empty() && extension.len() <= 8 => {
            extension.to_lowercase()
        }
        _ => String::new(),
    }
}

/// A file or an image as a cell shows it: its name.
pub fn display_file(value: &Value, spec: &ColumnSpec) -> String {
    match value {
        Value::Text(text) => file_name(text).to_owned(),
        _ => format_value(value, spec),
    }
}

/// A progress value's share as a percentage, for its bar's label and
/// for assistive technology; `None` for a value that is not a number.
pub fn progress_percent(value: &Value) -> Option<f64> {
    Some((number(value)? * 100.0).round())
}
