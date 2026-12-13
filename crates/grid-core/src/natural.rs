// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Natural order for text: runs of ASCII digits compare as the numbers
//! they write, so "item 2" comes before "item 10". Everything else
//! compares as the default text order does, by folded form (case and
//! common accents set aside). Strings that tie that way ("a01" and
//! "a1") are ordered by the default order, folded form then bytes, so
//! distinct strings never tie.

use std::cmp::Ordering;

use crate::fold;

/// How two strings order in natural order: see the module's notes.
/// Digit runs of any length compare without overflow: leading zeros
/// set aside, the longer run is the larger number, and runs of one
/// length compare digit by digit.
pub fn natural_cmp(a: &str, b: &str) -> Ordering {
    let (folded_a, folded_b) = (fold(a), fold(b));
    (natural_key(&folded_a), &folded_a, a).cmp(&(natural_key(&folded_b), &folded_b, b))
}

/// A key whose bytes order as the folded text does in natural order:
/// each run of digits becomes a `0` (so it still sorts where a digit
/// would among other characters), the run's length without its leading
/// zeros as four bytes, and those digits. Two keys compare as
/// [`natural_cmp`] compares, before its ties are broken.
pub(crate) fn natural_key(folded: &str) -> Vec<u8> {
    let bytes = folded.as_bytes();
    let mut key = Vec::with_capacity(bytes.len() + 8);
    let mut at = 0;
    while at < bytes.len() {
        if !bytes[at].is_ascii_digit() {
            key.push(bytes[at]);
            at += 1;
            continue;
        }
        let end = at + bytes[at..].iter().take_while(|byte| byte.is_ascii_digit()).count();
        let run = trim_zeros(&bytes[at..end]);
        key.push(b'0');
        // A run longer than four bytes can count is longer than any
        // string a cell holds; saturating keeps the order of the rest.
        key.extend_from_slice(&u32::try_from(run.len()).unwrap_or(u32::MAX).to_be_bytes());
        key.extend_from_slice(run);
        at = end;
    }
    key
}

fn trim_zeros(run: &[u8]) -> &[u8] {
    let zeros = run.iter().take_while(|byte| **byte == b'0').count();
    &run[zeros..]
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sorted(words: &[&str]) -> Vec<String> {
        let mut words: Vec<String> = words.iter().map(|word| (*word).to_owned()).collect();
        words.sort_by(|a, b| natural_cmp(a, b));
        words
    }

    #[test]
    fn digit_runs_compare_as_numbers() {
        assert_eq!(sorted(&["item 10", "item 2", "item 1"]), ["item 1", "item 2", "item 10"]);
        assert_eq!(sorted(&["v1.10", "v1.9", "V1.2"]), ["V1.2", "v1.9", "v1.10"]);
    }

    #[test]
    fn leading_zeros_tie_on_the_number_then_follow_the_default_order() {
        assert_eq!(sorted(&["a1", "a01", "a001", "a2"]), ["a001", "a01", "a1", "a2"]);
        assert_eq!(natural_cmp("a01", "a1"), Ordering::Less);
        assert_ne!(natural_cmp("A1", "a1"), Ordering::Equal);
    }

    #[test]
    fn a_hundred_digits_compare_without_overflow() {
        let big = format!("n{}", "9".repeat(100));
        let bigger = format!("n1{}", "0".repeat(100));
        assert_eq!(natural_cmp(&big, &bigger), Ordering::Less);
        assert_eq!(natural_cmp(&bigger, "n5"), Ordering::Greater);
    }

    #[test]
    fn the_key_puts_digit_runs_where_digits_go() {
        // Before and after the digits among other characters.
        assert_eq!(sorted(&["a:", "a5", "a/"]), ["a/", "a5", "a:"]);
        assert_eq!(sorted(&["a", "a1", "a1b", "a10"]), ["a", "a1", "a1b", "a10"]);
    }

    #[test]
    fn empty_text_comes_first_and_accents_fold() {
        assert_eq!(sorted(&["b", "", "Á2", "a10"]), ["", "Á2", "a10", "b"]);
    }
}
