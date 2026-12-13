// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Natural order for text: runs of decimal digits (ASCII, and those of
//! the scripts in [`ZEROS`]) compare as the numbers they write, so "item 2" comes before "item 10". Everything else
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
    let mut key = Vec::with_capacity(folded.len() + 8);
    let mut chars = folded.chars().peekable();
    let mut run = Vec::new();
    while let Some(c) = chars.next() {
        let Some(first) = digit_value(c) else {
            let mut buf = [0u8; 4];
            key.extend_from_slice(c.encode_utf8(&mut buf).as_bytes());
            continue;
        };
        run.clear();
        run.push(b'0' + first);
        while let Some(next) = chars.peek().and_then(|c| digit_value(*c)) {
            run.push(b'0' + next);
            chars.next();
        }
        let run = trim_zeros(&run);
        key.push(b'0');
        // A run longer than four bytes can count is longer than any
        // string a cell holds; saturating keeps the order of the rest.
        key.extend_from_slice(&u32::try_from(run.len()).unwrap_or(u32::MAX).to_be_bytes());
        key.extend_from_slice(run);
    }
    key
}

/// The first code point (the zero) of each run of ten decimal digits
/// natural order reads besides ASCII: Arabic-Indic, Extended
/// Arabic-Indic, N'Ko, the scripts of India, Thai, Lao, Tibetan,
/// Myanmar, Khmer, Mongolian and the full-width forms.
const ZEROS: [u32; 22] = [
    0x0660, 0x06F0, 0x07C0, 0x0966, 0x09E6, 0x0A66, 0x0AE6, 0x0B66, 0x0BE6, 0x0C66, 0x0CE6, 0x0D66,
    0x0DE6, 0x0E50, 0x0ED0, 0x0F20, 0x1040, 0x1090, 0x17E0, 0x1810, 0x1946, 0xFF10,
];

/// The value of a decimal digit: ASCII, or one of the runs in
/// [`ZEROS`]; `None` for any other character.
fn digit_value(c: char) -> Option<u8> {
    if let Some(value) = c.to_digit(10).filter(|_| c.is_ascii()) {
        return u8::try_from(value).ok();
    }
    let code = u32::from(c);
    ZEROS
        .iter()
        .find(|zero| (**zero..**zero + 10).contains(&code))
        .and_then(|zero| u8::try_from(code - zero).ok())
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
    fn digits_of_other_scripts_compare_as_numbers() {
        // Arabic-Indic 2 and 10, Devanagari 3, full-width 1.
        let words = ["n \u{0661}\u{0660}", "n \u{0662}", "n 3", "n \u{0969}0", "n \u{FF11}"];
        assert_eq!(
            sorted(&words),
            ["n \u{FF11}", "n \u{0662}", "n 3", "n \u{0661}\u{0660}", "n \u{0969}0"]
        );
        // The same number in two scripts ties on the number, then
        // follows the default order, so they never tie.
        assert_ne!(natural_cmp("a\u{0661}", "a1"), Ordering::Equal);
        assert_eq!(digit_value('\u{0E59}'), Some(9));
        assert_eq!(digit_value('\u{00B2}'), None);
        assert_eq!(digit_value('x'), None);
    }

    #[test]
    fn empty_text_comes_first_and_accents_fold() {
        assert_eq!(sorted(&["b", "", "Á2", "a10"]), ["", "Á2", "a10", "b"]);
    }
}
