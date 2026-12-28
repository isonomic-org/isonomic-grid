// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Breaking a shaped line of text into lines that fit a width.

use grid_layout::wrap_starts;

/// Ten pixels a letter.
fn even(text: &str) -> (Vec<(usize, f32)>, f32) {
    let stops: Vec<_> = text.char_indices().map(|(at, _)| (at, at as f32 * 10.0)).collect();
    (stops, text.len() as f32 * 10.0)
}

fn lines(text: &str, width: f32) -> Vec<&str> {
    let (stops, end) = even(text);
    let starts = wrap_starts(text, &stops, end, width);
    let mut cuts = vec![0];
    cuts.extend(&starts);
    cuts.push(text.len());
    cuts.windows(2).map(|pair| &text[pair[0]..pair[1]]).collect()
}

#[test]
fn words_go_to_the_next_line_whole() {
    assert_eq!(lines("one two three", 80.0), ["one two ", "three"]);
    assert_eq!(lines("one two three", 1000.0), ["one two three"]);
}

#[test]
fn a_word_wider_than_the_line_breaks_within_it() {
    assert_eq!(lines("abcdefghij", 40.0), ["abcd", "efgh", "ij"]);
    assert_eq!(lines("ab abcdefghij", 40.0), ["ab ", "abcd", "efgh", "ij"]);
}

#[test]
fn spaces_at_a_lines_end_hang_past_it() {
    assert_eq!(lines("abc      def", 40.0), ["abc      ", "def"]);
}

#[test]
fn no_width_breaks_nothing_and_nothing_panics() {
    for width in [0.0, -5.0, f32::NAN] {
        assert!(wrap_starts("abc def", &even("abc def").0, 70.0, width).is_empty());
    }
    assert!(wrap_starts("", &[], 0.0, 10.0).is_empty());
    // Stops that do not cover the text read as the line's end.
    assert_eq!(wrap_starts("abcdef", &[(0, 0.0)], 60.0, 25.0), vec![1]);
    // Letters of more than one byte break between letters.
    let text = "ééééé";
    let (stops, end) = even(text);
    let starts = wrap_starts(text, &stops, end, 45.0);
    assert!(starts.iter().all(|at| text.is_char_boundary(*at)));
}

#[test]
fn a_megabyte_of_text_wraps_in_one_pass() {
    let text = "word ".repeat(200_000);
    let (stops, end) = even(&text);
    let started = std::time::Instant::now();
    let starts = wrap_starts(&text, &stops, end, 100.0);
    assert_eq!(starts.len(), 99_999);
    assert!(started.elapsed().as_secs() < 2);
}

#[test]
fn rows_measured_taller_than_the_estimate_move_the_offsets_after_them() {
    use grid_layout::Axis;
    let mut axis = Axis::uniform(1_000, 24.0);
    for row in 10..=20 {
        axis.set_size(row, 48.0);
    }
    assert_eq!(axis.offset(21), 10.0 * 24.0 + 11.0 * 48.0);
    assert_eq!(axis.index_at(10.0 * 24.0 + 11.0 * 48.0), Some(21));
}

#[test]
fn an_anchor_keeps_its_row_at_the_top_while_rows_above_change_height() {
    use grid_layout::{Axis, ScrollAnchor};
    let mut axis = Axis::uniform(1_000, 24.0);
    let anchor = ScrollAnchor::at(&axis, 100.0 * 24.0 + 5.0);
    for row in 0..100 {
        axis.set_size(row, 24.0 + (row % 3) as f32 * 12.0);
    }
    let offset = anchor.offset(&axis);
    assert_eq!(axis.index_at(offset), Some(100));
    assert_eq!(offset - axis.offset(100), 5.0);
}

#[test]
fn a_height_set_and_looked_up_over_a_million_rows_is_quick() {
    use grid_layout::Axis;
    // Every row measured: the axis keeps prefix sums.
    let mut axis = Axis::variable(vec![24.0; 1_000_000]);
    let started = std::time::Instant::now();
    let mut seed = 7u64;
    for _ in 0..100_000 {
        seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        let row = (seed >> 33) as usize % 1_000_000;
        axis.set_size(row, 24.0 + (seed % 48) as f32);
        let _ = axis.index_at(axis.offset(row));
    }
    // Well under the budget even unoptimized: a set and a lookup each
    // take a few hundred nanoseconds in a release build.
    assert!(started.elapsed().as_secs() < 5);
}
