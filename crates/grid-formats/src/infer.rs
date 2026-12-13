// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Inference with options: a bounded sample, a rule for digits written
//! with leading zeros, and choices for text of few distinct values
//! when asked for.

use std::collections::{BTreeSet, HashSet};

use grid_core::{ColumnSpec, ColumnType, fold};

use crate::import::titles;
use crate::infer_type;

/// How column types are inferred from text fields.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct InferOptions {
    /// The most rows read to infer a type; the rest are checked when
    /// the data is loaded. At least one row is read.
    pub sample_rows: usize,
    /// Whether a column with a number written with leading zeros
    /// ("007", "-01") stays text, so the zeros are not lost. On by
    /// default. A lone "0" and a number such as "0.5" are not leading
    /// zeros.
    pub keep_leading_zeros: bool,
    /// When set, a text column of at most this many distinct values
    /// (ignoring case and accents, and at most half its filled fields)
    /// is inferred as a choice column. Off by default.
    pub choices: Option<usize>,
}

impl Default for InferOptions {
    fn default() -> Self {
        Self { sample_rows: 1_000, keep_leading_zeros: true, choices: None }
    }
}

impl InferOptions {
    /// The default options: a sample of 1,000 rows, leading zeros kept
    /// as text, no choices.
    pub fn new() -> Self {
        Self::default()
    }

    /// The same options with this many rows sampled.
    pub fn sample_rows(mut self, rows: usize) -> Self {
        self.sample_rows = rows;
        self
    }

    /// The same options with the leading-zero rule on or off.
    pub fn keep_leading_zeros(mut self, keep: bool) -> Self {
        self.keep_leading_zeros = keep;
        self
    }

    /// The same options inferring choice columns of at most this many
    /// distinct values.
    pub fn choices(mut self, most: usize) -> Self {
        self.choices = Some(most);
        self
    }
}

/// A number written with leading zeros: an optional sign, then a zero
/// followed by another digit before any decimal point ("007", "-01",
/// "00.5"). "0", "0.5" and "10" are not.
pub fn has_leading_zeros(field: &str) -> bool {
    let field = field.trim();
    let unsigned = field.strip_prefix(['-', '+']).unwrap_or(field);
    let bytes = unsigned.as_bytes();
    bytes.len() > 1
        && bytes[0] == b'0'
        && bytes[1].is_ascii_digit()
        && unsigned.bytes().all(|b| b.is_ascii_digit() || b == b'.')
}

/// An inferred column: its type and, for a choice column, its labels
/// in order.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Inferred {
    /// The column's type.
    pub ty: ColumnType,
    /// The labels of a choice column, sorted ignoring case and
    /// accents; empty for every other type.
    pub choices: Vec<String>,
}

/// The type of a column from its fields, under the options: the
/// narrowest type every non-empty field of the sample fits
/// ([`crate::infer_type`]), except that a number written with leading
/// zeros keeps the column text when the rule is on, and text of few
/// distinct values becomes a choice column when asked for. A column
/// with no filled field is text. A column of "1" and "0" only is an
/// integer: integers are tried before yes-or-no.
pub fn infer_column<'a>(
    fields: impl Iterator<Item = &'a str> + Clone,
    options: &InferOptions,
) -> Inferred {
    let sample = fields.take(options.sample_rows.max(1));
    let zeros = options.keep_leading_zeros && sample.clone().any(has_leading_zeros);
    let ty = if zeros { ColumnType::Text } else { infer_type(sample.clone()) };
    let text = Inferred { ty, choices: Vec::new() };
    let Some(most) = options.choices else { return text };
    if ty != ColumnType::Text {
        return text;
    }
    let mut seen = HashSet::new();
    let mut labels = BTreeSet::new();
    let mut filled = 0usize;
    for field in sample.map(str::trim).filter(|field| !field.is_empty()) {
        filled = filled.saturating_add(1);
        if seen.insert(fold(field)) {
            if seen.len() > most {
                return text;
            }
            labels.insert((fold(field), field.to_owned()));
        }
    }
    if seen.is_empty() || seen.len().saturating_mul(2) > filled {
        return text;
    }
    Inferred {
        ty: ColumnType::Choice,
        choices: labels.into_iter().map(|(_, label)| label).collect(),
    }
}

/// Titles for columns from their header text, one per column: text is
/// trimmed and kept; a blank one is `Column n` by position, counting
/// from 1; a title that repeats an earlier one, ignoring case and
/// accents, takes the first free suffix (`Name 2`, `Name 3`, …), so
/// every title is distinct.
pub fn unique_titles(header: &[Option<&str>]) -> Vec<String> {
    let given: Vec<(Option<&str>, usize)> =
        header.iter().enumerate().map(|(at, text)| (*text, at)).collect();
    let mut taken = HashSet::new();
    titles(given)
        .into_iter()
        .map(|title| {
            let mut unique = title.clone();
            let mut suffix = 2usize;
            while !taken.insert(fold(&unique)) {
                unique = format!("{title} {suffix}");
                suffix = suffix.saturating_add(1);
            }
            unique
        })
        .collect()
}

/// A column spec for an inferred column.
pub(crate) fn inferred_spec(id: &str, title: &str, inferred: &Inferred) -> ColumnSpec {
    let labels: Vec<&str> = inferred.choices.iter().map(String::as_str).collect();
    ColumnSpec::new(id, title, inferred.ty).choices(&labels)
}
