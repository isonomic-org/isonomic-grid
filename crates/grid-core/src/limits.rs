// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Bounds on what the grid takes in and hands out. Going past one
//! truncates or refuses; it never panics.

/// How deep a filter expression may nest. A single test is depth 1.
pub const MAX_FILTER_DEPTH: usize = 16;

/// Rows copied or exported in one action.
pub const MAX_EXPORT_ROWS: usize = 1_000_000;

/// Bytes of text accepted by one paste.
pub const MAX_PASTE_BYTES: usize = 64 << 20;

/// Characters of a cell's text that are painted. The rest is reached
/// in the editor and by copy.
pub const MAX_PAINTED_CHARS: usize = 2_000;

/// Distinct values a column's facet lists. Past this the menu offers
/// search only.
pub const MAX_FACET_VALUES: usize = 10_000;

/// Cells one find collects.
pub const MAX_FIND_MATCHES: usize = 100_000;
