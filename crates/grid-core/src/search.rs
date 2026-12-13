// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};

/// How [`crate::ViewQuery::search`] reads its text. They save with
/// the view, as part of the query.
///
/// By default the text is looked for whole, ignoring case and
/// accents, as in 1.0. The options change that:
///
/// ```
/// use grid_core::SearchOptions;
///
/// let options = SearchOptions::default().words(true).whole_words(true).exact_case(true);
/// assert!(options.is_words() && options.is_whole_words() && options.is_exact_case());
/// assert!(!options.is_regex());
/// assert!(!options.is_default());
/// ```
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct SearchOptions {
    /// The text is read word by word: every word must appear, in any
    /// order, in some searched column of the row; a phrase in double
    /// quotes is one word.
    pub words: bool,
    /// The text, or each word, matches only where it stands whole: the
    /// characters on either side, if any, are not letters, digits or
    /// `_`.
    pub whole_words: bool,
    /// Case and accents count: "zurich" does not match "Zürich".
    pub exact_case: bool,
    /// The whole text is one regular expression, not words.
    pub regex: bool,
}

impl SearchOptions {
    /// The options with word-by-word reading on or off.
    #[must_use]
    pub fn words(mut self, on: bool) -> Self {
        self.words = on;
        self
    }

    /// Whether the text is read word by word.
    pub fn is_words(&self) -> bool {
        self.words
    }

    /// The options with whole words on or off.
    #[must_use]
    pub fn whole_words(mut self, on: bool) -> Self {
        self.whole_words = on;
        self
    }

    /// The options with exact case on or off.
    #[must_use]
    pub fn exact_case(mut self, on: bool) -> Self {
        self.exact_case = on;
        self
    }

    /// The options with regular expressions on or off.
    #[must_use]
    pub fn regex(mut self, on: bool) -> Self {
        self.regex = on;
        self
    }

    /// Whether words match only whole.
    pub fn is_whole_words(&self) -> bool {
        self.whole_words
    }

    /// Whether case and accents count.
    pub fn is_exact_case(&self) -> bool {
        self.exact_case
    }

    /// Whether the text is a regular expression.
    pub fn is_regex(&self) -> bool {
        self.regex
    }

    /// Whether these are the default options: the text whole, ignoring
    /// case and accents.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
