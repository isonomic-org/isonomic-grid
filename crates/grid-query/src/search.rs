// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Search: the rows holding a text in some searched column.

use grid_core::limits::MAX_SEARCH_WORDS;
use grid_core::{Column, ColumnType, SearchOptions, Table, Value, fold};

use crate::Bitmap;
use crate::filter::text_matches;
use crate::pattern::{Pattern, PatternError};

/// The words of a search, in order: runs of text between spaces, and
/// phrases in double quotes, each kept whole. An unclosed quote runs
/// to the end. Past [`MAX_SEARCH_WORDS`] the rest are ignored.
///
/// ```
/// assert_eq!(grid_query::search_words(r#"zur "new york" x"#), ["zur", "new york", "x"]);
/// ```
pub fn search_words(text: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut rest = text;
    while words.len() < MAX_SEARCH_WORDS {
        rest = rest.trim_start();
        let Some(first) = rest.chars().next() else { break };
        let (word, after) = if first == '"' {
            let inner = &rest[1..];
            match inner.find('"') {
                Some(end) => (&inner[..end], &inner[end + 1..]),
                None => (inner, ""),
            }
        } else {
            let end = rest.find(|c: char| c.is_whitespace() || c == '"').unwrap_or(rest.len());
            (&rest[..end], &rest[end..])
        };
        // A phrase keeps its inner spaces but not its outer ones.
        let word = word.trim();
        if !word.is_empty() {
            words.push(word.to_owned());
        }
        rest = after;
    }
    words
}

/// Why a search cannot be run as written: a regular expression that
/// does not compile. Such a search keeps no rows.
pub fn search_problem(text: &str, options: &SearchOptions) -> Option<PatternError> {
    if !options.is_regex() || text.trim().is_empty() {
        return None;
    }
    Pattern::new(text.trim(), options.is_exact_case(), options.is_whole_words()).err()
}

/// One thing a row must hold.
enum Test {
    /// A word, already folded unless case counts.
    Word {
        needle: String,
        exact: bool,
        whole: bool,
    },
    Pattern(Pattern),
}

impl Test {
    fn hits(&self, hay: &str) -> bool {
        match self {
            Self::Pattern(pattern) => pattern.is_match(hay),
            Self::Word { needle, exact: false, whole: false } => text_matches(hay, needle, false),
            Self::Word { needle, exact, whole } => {
                let folded;
                let hay = if *exact {
                    hay
                } else {
                    folded = fold(hay);
                    &folded
                };
                if !whole {
                    return hay.contains(needle.as_str());
                }
                hay.match_indices(needle.as_str()).any(|(at, found)| {
                    let before = hay[..at].chars().next_back();
                    let after = hay[at + found.len()..].chars().next();
                    !before.is_some_and(crate::pattern::is_word)
                        && !after.is_some_and(crate::pattern::is_word)
                })
            }
        }
    }
}

/// The tests a search makes, or `None` when its expression does not
/// compile.
fn tests(text: &str, options: &SearchOptions) -> Option<Vec<Test>> {
    let (exact, whole) = (options.is_exact_case(), options.is_whole_words());
    if options.is_regex() {
        return Pattern::new(text.trim(), exact, whole).ok().map(|p| vec![Test::Pattern(p)]);
    }
    let words = match options.is_words() {
        true => search_words(text),
        false => vec![text.trim().to_owned()],
    }
    .into_iter();
    Some(
        words
            .map(|word| Test::Word { needle: if exact { word } else { fold(&word) }, exact, whole })
            .filter(|test| !matches!(test, Test::Word { needle, .. } if needle.is_empty()))
            .collect(),
    )
}

/// The rows whose text, in some of the given columns, contains the
/// search text, ignoring case and accents. Gives what [`search_with`]
/// gives with the default options.
pub fn search(table: &Table, text: &str, columns: &[usize]) -> Bitmap {
    search_with(table, text, &SearchOptions::default(), columns)
}

/// The rows whose text, in the given columns, holds the search text as
/// `options` read it. Text columns are tested once per distinct value;
/// a choice column tests its labels. A regular expression that does
/// not compile keeps no rows ([`search_problem`] says why).
pub fn search_with(
    table: &Table,
    text: &str,
    options: &SearchOptions,
    columns: &[usize],
) -> Bitmap {
    let len = table.len();
    if text.trim().is_empty() {
        return Bitmap::new(len, true);
    }
    let Some(tests) = tests(text, options) else { return Bitmap::new(len, false) };
    let mut out = Bitmap::new(len, true);
    for test in &tests {
        // An expression that matches empty text matches every row,
        // those with no text included.
        if matches!(test, Test::Pattern(pattern) if pattern.is_match("")) {
            continue;
        }
        let mut hit = Bitmap::new(len, false);
        for index in columns {
            let Some((spec, column)) = table.column(*index) else { continue };
            let found = match column {
                Column::Text(text) => {
                    let hits: Vec<bool> =
                        text.dictionary().iter().map(|entry| test.hits(entry)).collect();
                    let (codes, valid) = (text.codes(), text.validity());
                    Bitmap::from_fn(len, |row| valid[row] && hits[codes[row] as usize])
                }
                _ if spec.ty == ColumnType::Choice => {
                    let hits: Vec<bool> =
                        spec.choices.iter().map(|label| test.hits(label)).collect();
                    Bitmap::from_fn(len, |row| match column.get(spec.ty, row) {
                        Value::Choice(choice) => hits.get(choice as usize).copied() == Some(true),
                        _ => false,
                    })
                }
                _ => continue,
            };
            hit.or(&found);
        }
        out.and(&hit);
    }
    out
}

#[cfg(test)]
#[path = "search_tests.rs"]
mod tests;
