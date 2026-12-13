// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Regular expressions for search, matched in time linear in the text:
//! every place the expression could be is followed at once, so no
//! expression backtracks, however it is written.
//!
//! The syntax is the common core: literals; `.`; classes such as
//! `[a-z]`, `[^0-9]`; `\d`, `\w`, `\s` and their negations; `^` and `$`
//! for the start and end of the text; `\b` and `\B`; groups `( )` and
//! `(?: )`; `|`; and `*`, `+`, `?`, `{n}`, `{n,}`, `{n,m}`, each
//! optionally followed by `?`. Back-references and look-around are
//! refused. An expression is refused past
//! [`MAX_PATTERN_CHARS`](grid_core::limits::MAX_PATTERN_CHARS)
//! characters or [`MAX_PATTERN_STEPS`](grid_core::limits::MAX_PATTERN_STEPS)
//! compiled steps.
//!
//! ```
//! use grid_query::pattern::Pattern;
//!
//! let pattern = Pattern::new("^a.*z$", false, false).unwrap();
//! assert!(pattern.is_match("abcz"));
//! assert!(!pattern.is_match("abc"));
//! assert!(Pattern::new("(", false, false).is_err());
//! ```

mod parse;
mod vm;

use std::fmt;

use grid_core::fold;
use grid_core::limits::{MAX_PATTERN_CHARS, MAX_PATTERN_STEPS};

/// Why a regular expression was refused.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PatternError {
    /// Longer than the limit, in characters.
    TooLong,
    /// More compiled steps than the limit.
    TooLarge,
    /// Not well formed: what is wrong, and at which character.
    Syntax {
        /// The character's position, counted from 0.
        at: usize,
        /// What is wrong there.
        problem: &'static str,
    },
}

impl fmt::Display for PatternError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::TooLong => {
                write!(f, "The expression is longer than {MAX_PATTERN_CHARS} characters")
            }
            Self::TooLarge => write!(f, "The expression is too large"),
            Self::Syntax { at, problem } => write!(f, "{problem} at character {}", at + 1),
        }
    }
}

impl std::error::Error for PatternError {}

/// A compiled regular expression.
#[derive(Clone, Debug)]
pub struct Pattern {
    program: vm::Program,
    exact_case: bool,
}

impl Pattern {
    /// Compiles `source`. Without `exact_case`, case and accents are
    /// ignored, as search ignores them; with `whole_words`, a match
    /// must not have a letter, digit or `_` just before or after it.
    pub fn new(source: &str, exact_case: bool, whole_words: bool) -> Result<Self, PatternError> {
        if source.chars().nth(MAX_PATTERN_CHARS).is_some() {
            return Err(PatternError::TooLong);
        }
        let node = parse::parse(source, !exact_case)?;
        let program = vm::compile(&node, whole_words, MAX_PATTERN_STEPS)?;
        Ok(Self { program, exact_case })
    }

    /// Whether the expression matches somewhere in `text`.
    pub fn is_match(&self, text: &str) -> bool {
        if self.exact_case {
            self.program.is_match(text)
        } else {
            self.program.is_match(&fold(text))
        }
    }
}

/// Whether `c` is a word character: a letter, a digit or `_`.
pub(crate) fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

#[cfg(test)]
mod tests;
