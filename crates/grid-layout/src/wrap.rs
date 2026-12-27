// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

/// Where a line of text breaks to fit a width: the byte index each line
/// after the first starts at, so no break means one line.
///
/// `stops` are the byte index and the left edge of each glyph, in the
/// order of the text, and `end` the line's whole width. A line breaks
/// before the last word that starts on it, or within a word longer than
/// the width; spaces at a line's end hang past it. A width that is not a
/// number above zero breaks nothing.
///
/// ```
/// use grid_layout::wrap_starts;
///
/// // Ten pixels a letter, thirty-five wide.
/// let text = "ab cd efghij";
/// let stops: Vec<(usize, f32)> = (0..text.len()).map(|at| (at, at as f32 * 10.0)).collect();
/// assert_eq!(wrap_starts(text, &stops, 120.0, 35.0), vec![3, 6, 9]);
/// ```
pub fn wrap_starts(text: &str, stops: &[(usize, f32)], end: f32, width: f32) -> Vec<usize> {
    let mut starts = Vec::new();
    if width.is_nan() || width <= 0.0 || end.is_nan() || end <= width {
        return starts;
    }
    // The left edge of the glyph at or after a byte index.
    let x = |at: usize| match stops.binary_search_by_key(&at, |(index, _)| *index) {
        Ok(found) => stops[found].1,
        Err(next) => stops.get(next).map_or(end, |(_, x)| *x),
    };
    let (mut start, mut start_x) = (0, 0.0);
    let mut word = None;
    let mut after_space = false;
    for (at, letter) in text.char_indices() {
        if letter.is_whitespace() {
            after_space = true;
            continue;
        }
        if after_space && at > start {
            word = Some(at);
        }
        after_space = false;
        let right = x(at + letter.len_utf8());
        if right - start_x > width && at > start {
            let next = word.take().filter(|word| *word > start).unwrap_or(at);
            starts.push(next);
            (start, start_x) = (next, x(next));
        }
    }
    starts
}
