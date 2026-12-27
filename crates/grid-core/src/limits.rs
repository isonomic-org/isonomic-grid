// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounds on what the grid takes in and hands out. Going past one
//! truncates or refuses; it never panics.

/// How deep a filter expression may nest. A single test is depth 1.
pub const MAX_FILTER_DEPTH: usize = 16;

/// Bytes of the text a filter's text test looks for ("contains" and
/// the rest). A longer needle is refused.
pub const MAX_FILTER_TEXT_BYTES: usize = 64 << 10;

/// Edits one batch may hold; a longer batch is refused before any is
/// made.
pub const MAX_BATCH_EDITS: usize = 1_000_000;

/// Rows copied or exported in one action.
pub const MAX_EXPORT_ROWS: usize = 1_000_000;

/// Bytes of text accepted by one paste.
pub const MAX_PASTE_BYTES: usize = 64 << 20;

/// Characters of a cell's text that are painted. The rest is reached
/// in the editor and by copy.
pub const MAX_PAINTED_CHARS: usize = 2_000;

/// Characters of a cell's value given to assistive technology: more
/// than are painted, so a cell cut at its edge or at the painted
/// length is heard further, and few enough for a screen reader to take.
pub const MAX_SPOKEN_CHARS: usize = 4_000;

/// Distinct values a column's facet lists. Past this the menu offers
/// search only.
pub const MAX_FACET_VALUES: usize = 10_000;

/// Cells one find collects.
pub const MAX_FIND_MATCHES: usize = 100_000;

/// The most characters of a column's description a tooltip or
/// assistive technology is given; past it the text is cut with an
/// ellipsis.
pub const MAX_DESCRIPTION_CHARS: usize = 1_000;

/// Cells whose declared type's view is drawn as a live widget at
/// once; a cell asked for past it is painted as it is until another
/// frees.
pub const MAX_LIVE_WIDGETS: usize = 50;

/// Text cut to at most `most` characters, with an ellipsis when cut.
/// Reads no further than the cut, however long the text.
pub fn cut_text(text: &str, most: usize) -> std::borrow::Cow<'_, str> {
    match text.char_indices().nth(most) {
        Some((at, _)) => format!("{}…", &text[..at]).into(),
        None => text.into(),
    }
}

/// The most characters a column's title may have when it is renamed.
pub const MAX_TITLE_CHARS: usize = 256;

/// Words of a search that are looked for; the rest are ignored.
pub const MAX_SEARCH_WORDS: usize = 64;

/// Characters of a search's regular expression. A longer one is
/// refused when it is compiled.
pub const MAX_PATTERN_CHARS: usize = 1_000;

/// Steps of a compiled regular expression, counted after repetitions
/// such as `a{3}` are spelled out. A larger one is refused.
pub const MAX_PATTERN_STEPS: usize = 10_000;
