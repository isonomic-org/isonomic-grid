// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use super::{Pattern, PatternError};

fn matches(source: &str, text: &str) -> bool {
    Pattern::new(source, false, false).unwrap().is_match(text)
}

#[test]
fn anchors_and_any() {
    assert!(matches("^a.*z$", "abcz"));
    assert!(!matches("^a.*z$", "abcza"));
    assert!(matches("b", "abc"));
    assert!(!matches("^b", "abc"));
}

#[test]
fn an_empty_match_matches_every_text() {
    for source in ["", "x*", "^", "(a|)"] {
        assert!(matches(source, ""), "{source}");
        assert!(matches(source, "anything"), "{source}");
    }
}

#[test]
fn classes_alternatives_and_counts() {
    assert!(matches("^[0-9]{3}-[0-9]{2,}$", "123-45"));
    assert!(!matches("^[0-9]{3}-[0-9]{2,}$", "123-4"));
    assert!(matches("^(cat|dog)s?$", "dogs"));
    assert!(!matches("^(?:cat|dog)s?$", "cow"));
    assert!(matches("^[^a-c]+$", "xyz"));
    assert!(!matches("^[^a-c]+$", "xbz"));
    assert!(matches(r"^\d+\s\w+$", "42 apples"));
    assert!(matches(r"^\D+$", "abc"));
    assert!(matches(r"a\.b", "a.b"));
    assert!(!matches(r"a\.b", "axb"));
    assert!(matches("^a{2}?$", "aa"));
    assert!(matches(r"[\d.]+", "3.5"));
}

#[test]
fn case_and_accents_follow_the_option() {
    assert!(matches("^zurich$", "Zürich"));
    assert!(matches("^ZÜR", "zurich"));
    assert!(matches("^[A-Z]ur", "zurich"));
    assert!(matches("^[é]", "Ecole"));
    let exact = Pattern::new("^Zürich$", true, false).unwrap();
    assert!(exact.is_match("Zürich"));
    assert!(!exact.is_match("zürich"));
    assert!(!exact.is_match("Zurich"));
}

#[test]
fn word_boundaries() {
    assert!(matches(r"\bcat\b", "the cat."));
    assert!(!matches(r"\bcat\b", "category"));
    assert!(matches(r"cat\B", "category"));
    let whole = Pattern::new("cat", false, true).unwrap();
    assert!(whole.is_match("a cat, a dog"));
    assert!(!whole.is_match("category"));
    assert!(!whole.is_match("bobcat"));
}

#[test]
fn malformed_expressions_are_refused() {
    for source in [
        "(", ")", "a)", "[a", "*a", "a{", "a{2,1}", "a{5000}", r"\1", "(?=a)", "z-a]", "[z-a]",
        "\\",
    ] {
        let refused = Pattern::new(source, false, false);
        if source == "z-a]" {
            assert!(refused.is_ok(), "a ] alone is a literal");
            continue;
        }
        assert!(matches!(refused, Err(PatternError::Syntax { .. })), "{source}: {refused:?}");
    }
    let error = Pattern::new("(", false, false).unwrap_err();
    assert_eq!(error.to_string(), "Missing ) at character 2");
}

#[test]
fn long_and_large_expressions_are_refused_quickly() {
    let long = "a".repeat(10_000);
    assert_eq!(Pattern::new(&long, false, false).unwrap_err(), PatternError::TooLong);
    let large = "(a{1000}){1000}";
    assert_eq!(Pattern::new(large, false, false).unwrap_err(), PatternError::TooLarge);
    let nested = "(".repeat(100) + &")".repeat(100);
    assert!(Pattern::new(&nested, false, false).is_err());
}

#[test]
fn a_backtracking_trap_runs_in_linear_time() {
    let pattern = Pattern::new("^(a+)+$", false, false).unwrap();
    let text = "a".repeat(5_000) + "!";
    // Backtracking would not finish; following every place at once does.
    assert!(!pattern.is_match(&text));
    let pattern = Pattern::new("(x*)*y", false, false).unwrap();
    assert!(!pattern.is_match(&"x".repeat(5_000)));
}
