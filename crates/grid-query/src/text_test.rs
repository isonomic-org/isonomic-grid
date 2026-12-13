// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text tests of a filter: contains, starts with, ends with and equal
//! ignoring case and accents, and the exact forms of the first three,
//! where case and accents count. A test is decided once per distinct
//! string of a column's dictionary (or per label of a choice column),
//! and rows then by their code.

use grid_core::{Compare, fold};

use crate::filter::text_matches;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Kind {
    Contains,
    Starts,
    Ends,
    Equal,
}

/// A text test with its needle, ready to try against many strings.
pub(crate) struct TextTest {
    kind: Kind,
    exact: bool,
    /// Folded unless the test is exact.
    needle: String,
}

/// Whether a comparison tests text, not order or equality of values.
pub(crate) fn is_text_test(test: Compare) -> bool {
    kind_of(test).is_some()
}

fn kind_of(test: Compare) -> Option<(Kind, bool)> {
    Some(match test {
        Compare::Contains => (Kind::Contains, false),
        Compare::StartsWith => (Kind::Starts, false),
        Compare::EndsWith => (Kind::Ends, false),
        Compare::EqIgnoringCase => (Kind::Equal, false),
        Compare::ContainsExact => (Kind::Contains, true),
        Compare::StartsWithExact => (Kind::Starts, true),
        Compare::EndsWithExact => (Kind::Ends, true),
        _ => return None,
    })
}

impl TextTest {
    /// The test a comparison makes of `wanted`; `None` for one that is
    /// not a text test.
    pub(crate) fn new(test: Compare, wanted: &str) -> Option<Self> {
        let (kind, exact) = kind_of(test)?;
        let needle = if exact { wanted.to_owned() } else { fold(wanted) };
        Some(Self { kind, exact, needle })
    }

    /// Whether a string passes. An empty needle passes every string,
    /// but for equality, which only the empty string passes.
    pub(crate) fn hits(&self, hay: &str) -> bool {
        let needle = self.needle.as_str();
        if self.exact {
            return match self.kind {
                Kind::Contains => hay.contains(needle),
                Kind::Starts => hay.starts_with(needle),
                Kind::Ends => hay.ends_with(needle),
                Kind::Equal => hay == needle,
            };
        }
        match self.kind {
            Kind::Contains => text_matches(hay, needle, false),
            Kind::Starts => text_matches(hay, needle, true),
            Kind::Ends if hay.is_ascii() && needle.is_ascii() => {
                hay.len() >= needle.len()
                    && hay.as_bytes()[hay.len() - needle.len()..]
                        .eq_ignore_ascii_case(needle.as_bytes())
            }
            Kind::Ends => fold(hay).ends_with(needle),
            Kind::Equal if hay.is_ascii() && needle.is_ascii() => hay.eq_ignore_ascii_case(needle),
            Kind::Equal => fold(hay) == needle,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hits(test: Compare, needle: &str, hay: &str) -> bool {
        TextTest::new(test, needle).is_some_and(|test| test.hits(hay))
    }

    #[test]
    fn each_test_ignores_case_and_accents_unless_exact() {
        assert!(hits(Compare::Contains, "ZUR", "Zürich"));
        assert!(hits(Compare::StartsWith, "zu", "Zürich"));
        assert!(!hits(Compare::StartsWith, "zu", "Bazurka"));
        assert!(hits(Compare::EndsWith, "ICH", "Zürich"));
        assert!(hits(Compare::EndsWith, "rich", "ZÜRICH"));
        assert!(hits(Compare::EqIgnoringCase, "zurich", "Zürich"));
        assert!(!hits(Compare::EqIgnoringCase, "zurich ", "Zürich"));
        assert!(!hits(Compare::ContainsExact, "zur", "Zürich"));
        assert!(hits(Compare::ContainsExact, "Zür", "Zürich"));
        assert!(!hits(Compare::StartsWithExact, "zü", "Zürich"));
        assert!(hits(Compare::EndsWithExact, "rich", "Zürich"));
        assert!(!hits(Compare::EndsWithExact, "RICH", "Zürich"));
    }

    #[test]
    fn an_empty_needle_passes_everything_but_for_equality() {
        for test in [Compare::Contains, Compare::EndsWith, Compare::StartsWithExact] {
            assert!(hits(test, "", "anything"));
        }
        assert!(hits(Compare::EqIgnoringCase, "", ""));
        assert!(!hits(Compare::EqIgnoringCase, "", "x"));
        assert!(!hits(Compare::Eq, "", ""), "not a text test");
    }

    #[test]
    fn a_needle_longer_than_the_text_never_matches() {
        assert!(!hits(Compare::EndsWith, "longer", "ong"));
        assert!(!hits(Compare::EndsWithExact, "longer", "ong"));
    }
}
