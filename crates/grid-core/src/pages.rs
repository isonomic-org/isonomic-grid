// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pages of rows, as an alternative to scrolling through all of them:
//! which rows a page holds, how many pages there are, and what the page
//! info says.

use std::ops::Range;

use serde::{Deserialize, Serialize};

use crate::Count;

/// The fewest rows a page holds; a smaller size, as from a saved
/// view, is raised to it.
pub const MIN_PAGE_SIZE: usize = 1;

/// The most rows a page holds; a larger size is lowered to it.
pub const MAX_PAGE_SIZE: usize = 100_000;

/// The page sizes a page size control offers.
pub const PAGE_SIZES: [usize; 5] = [25, 50, 100, 250, 1_000];

/// The sizes a page size control offers with `size`: the usual
/// [`PAGE_SIZES`], and `size` among them in order when it is not one.
///
/// ```
/// assert_eq!(grid_core::page_sizes(100), vec![25, 50, 100, 250, 1_000]);
/// assert_eq!(grid_core::page_sizes(70), vec![25, 50, 70, 100, 250, 1_000]);
/// ```
pub fn page_sizes(size: usize) -> Vec<usize> {
    let size = size.clamp(MIN_PAGE_SIZE, MAX_PAGE_SIZE);
    let mut sizes = PAGE_SIZES.to_vec();
    if let Err(at) = sizes.binary_search(&size) {
        sizes.insert(at, size);
    }
    sizes
}

/// A page of rows: its size and which page, counted from 0.
///
/// ```
/// use grid_core::{Count, Pages};
/// let pages = Pages::new(100).at(2);
/// assert_eq!(pages.range(), 200..300);
/// assert_eq!(pages.page_count(Count::Exact(1_234)), Some(13));
/// assert_eq!(pages.at(1).info(Count::Exact(1_234)), "Rows 101 to 200 of 1,234");
/// ```
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct Pages {
    /// Rows a page holds, from [`MIN_PAGE_SIZE`] to [`MAX_PAGE_SIZE`].
    pub size: usize,
    /// The page shown, counted from 0.
    pub page: usize,
}

impl Default for Pages {
    fn default() -> Self {
        Self::new(100)
    }
}

impl Pages {
    /// The first page of `size` rows, the size held to its bounds.
    pub fn new(size: usize) -> Self {
        Self { size: size.clamp(MIN_PAGE_SIZE, MAX_PAGE_SIZE), page: 0 }
    }

    /// The same size at another page.
    pub fn at(self, page: usize) -> Self {
        Self { page, ..self }
    }

    /// The rows of the page, by position in the result.
    pub fn range(&self) -> Range<usize> {
        let size = self.size.clamp(MIN_PAGE_SIZE, MAX_PAGE_SIZE);
        let start = self.page.saturating_mul(size);
        start..start.saturating_add(size)
    }

    /// The rows of the page within a result of `len` rows.
    pub fn range_in(&self, len: usize) -> Range<usize> {
        let range = self.range();
        range.start.min(len)..range.end.min(len)
    }

    /// How many pages the rows fill, at least one; `None` when the
    /// count is not exact.
    pub fn page_count(&self, count: Count) -> Option<usize> {
        let Count::Exact(rows) = count else { return None };
        let size = self.size.clamp(MIN_PAGE_SIZE, MAX_PAGE_SIZE);
        Some(rows.div_ceil(size).max(1))
    }

    /// The page held to the pages there are: past the last, the last.
    pub fn clamped(self, count: Count) -> Self {
        match self.page_count(count) {
            Some(pages) => self.at(self.page.min(pages - 1)),
            None => self,
        }
    }

    /// Whether there is a page before this one.
    pub fn has_previous(&self) -> bool {
        self.page > 0
    }

    /// Whether there is a page after this one. With a count that is not
    /// exact, there is while this page is full (`shown` rows of it).
    pub fn has_next(&self, count: Count, shown: usize) -> bool {
        match self.page_count(count) {
            Some(pages) => self.page + 1 < pages,
            None => shown >= self.size,
        }
    }

    /// What the page info says: "Rows 101 to 200 of 1,234", "Rows 101
    /// to 200 of at least 300", "Rows 101 to 200", or "No rows".
    pub fn info(&self, count: Count) -> String {
        let total = match count {
            Count::Exact(rows) | Count::AtLeast(rows) => Some(rows),
            Count::Unknown => None,
        };
        let range = match total {
            Some(rows) => self.range_in(rows),
            None => self.range(),
        };
        if range.is_empty() {
            return "No rows".to_owned();
        }
        let (first, last) = (grouped(range.start + 1), grouped(range.end));
        match count {
            Count::Exact(rows) => format!("Rows {first} to {last} of {}", grouped(rows)),
            Count::AtLeast(rows) => format!("Rows {first} to {last} of at least {}", grouped(rows)),
            Count::Unknown => format!("Rows {first} to {last}"),
        }
    }
}

/// A count with its digits grouped by thousands: "1,234".
fn grouped(count: usize) -> String {
    let digits = count.to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (at, digit) in digits.chars().enumerate() {
        if at > 0 && (digits.len() - at).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn page_three_of_size_one_hundred_is_rows_two_hundred_to_three_hundred() {
        assert_eq!(Pages::new(100).at(2).range(), 200..300);
    }

    #[test]
    fn sizes_from_saved_state_are_held_to_bounds() {
        assert_eq!(Pages::new(0).size, MIN_PAGE_SIZE);
        assert_eq!(Pages::new(usize::MAX).size, MAX_PAGE_SIZE);
        // A size set directly out of bounds still gives a sane range.
        let odd = Pages { size: 0, page: 3 };
        assert_eq!(odd.range(), 3..4);
        assert_eq!(Pages { size: 0, page: usize::MAX }.range().len(), 0);
    }

    #[test]
    fn a_saved_page_reads_with_missing_fields_and_any_size() {
        let read: Pages = serde_json::from_str(r#"{ "page": 2 }"#).unwrap();
        assert_eq!(read, Pages::new(100).at(2));
        let zero: Pages = serde_json::from_str(r#"{ "size": 0, "page": 1 }"#).unwrap();
        // Read as saved; held to bounds when shown.
        assert_eq!(Pages::new(zero.size).size, MIN_PAGE_SIZE);
    }

    #[test]
    fn counts_pages_and_ends() {
        let pages = Pages::new(100);
        assert_eq!(pages.page_count(Count::Exact(0)), Some(1));
        assert_eq!(pages.page_count(Count::Exact(100)), Some(1));
        assert_eq!(pages.page_count(Count::Exact(101)), Some(2));
        assert_eq!(pages.page_count(Count::Unknown), None);
        // Larger than the result: one page, no next.
        assert!(!pages.has_next(Count::Exact(40), 40) && !pages.has_previous());
        // The last page is shorter.
        assert_eq!(pages.at(12).range_in(1_234), 1_200..1_234);
        assert_eq!(pages.at(12).info(Count::Exact(1_234)), "Rows 1,201 to 1,234 of 1,234");
        // Past the end goes to the last page there is.
        assert_eq!(pages.at(20).clamped(Count::Exact(1_234)).page, 12);
        // Unknown count: next while the page is full.
        assert!(pages.has_next(Count::Unknown, 100));
        assert!(!pages.has_next(Count::Unknown, 99));
        assert_eq!(pages.at(1).info(Count::Unknown), "Rows 101 to 200");
        assert_eq!(pages.info(Count::Exact(0)), "No rows");
    }
}
