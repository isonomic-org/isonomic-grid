// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Merged cells: areas of rows and columns that lay out, paint, hit
//! test and take the keyboard as one cell, the top-left one.

/// The most rows or columns one merged area covers.
pub const MOST_MERGED: usize = 10_000;
/// The most merged areas a grid holds.
pub const MOST_MERGES: usize = 10_000;

/// An area of cells merged into its top-left one, by view row and
/// column.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Merge {
    /// The top row.
    pub row: usize,
    /// The left column.
    pub column: usize,
    /// How many rows it covers, at least one.
    pub rows: usize,
    /// How many columns it covers, at least one.
    pub columns: usize,
}

impl Merge {
    /// An area `rows` tall and `columns` wide from its top-left cell.
    pub fn new(row: usize, column: usize, rows: usize, columns: usize) -> Self {
        Self { row, column, rows, columns }
    }

    /// Whether it covers a cell.
    pub fn covers(&self, row: usize, column: usize) -> bool {
        (self.row..self.row.saturating_add(self.rows)).contains(&row)
            && (self.column..self.column.saturating_add(self.columns)).contains(&column)
    }

    fn overlaps(&self, other: &Merge) -> bool {
        let across = |a: usize, n: usize, b: usize, m: usize| {
            a < b.saturating_add(m) && b < a.saturating_add(n)
        };
        across(self.row, self.rows, other.row, other.rows)
            && across(self.column, self.columns, other.column, other.columns)
    }
}

/// Why a merged area was refused.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum MergeRefusal {
    /// It covers one cell, or none.
    TooSmall,
    /// It covers more than [`MOST_MERGED`] rows or columns.
    TooLarge,
    /// It overlaps an area taken before it.
    Overlaps,
    /// There are already [`MOST_MERGES`] areas.
    TooMany,
    /// It names a row or column there is not, or runs past the last.
    Outside,
}

/// The merged areas of a grid, none overlapping, found by any cell
/// they cover.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Merges {
    /// By top row, then left column.
    areas: Vec<Merge>,
}

impl Merges {
    /// Takes areas in order, refusing each that is too small, too large
    /// or overlaps one taken before it; says which were refused, by
    /// their place in `areas`, and why.
    pub fn new(areas: impl IntoIterator<Item = Merge>) -> (Self, Vec<(usize, MergeRefusal)>) {
        let mut merges = Self::default();
        let mut refused = Vec::new();
        for (at, area) in areas.into_iter().enumerate() {
            if let Err(why) = merges.add(area) {
                refused.push((at, why));
            }
        }
        (merges, refused)
    }

    /// Adds one area, unless it is refused.
    pub fn add(&mut self, area: Merge) -> Result<(), MergeRefusal> {
        if area.rows == 0 || area.columns == 0 || area.rows * area.columns == 1 {
            return Err(MergeRefusal::TooSmall);
        }
        if area.rows > MOST_MERGED || area.columns > MOST_MERGED {
            return Err(MergeRefusal::TooLarge);
        }
        if self.areas.len() >= MOST_MERGES {
            return Err(MergeRefusal::TooMany);
        }
        if self.near(area.row, area.row + area.rows - 1).any(|other| other.overlaps(&area)) {
            return Err(MergeRefusal::Overlaps);
        }
        let at =
            self.areas.partition_point(|other| (other.row, other.column) < (area.row, area.column));
        self.areas.insert(at, area);
        Ok(())
    }

    /// The areas that could cover a row from `first` to `last`: those
    /// whose top row is no more than [`MOST_MERGED`] rows above.
    fn near(&self, first: usize, last: usize) -> impl Iterator<Item = &Merge> {
        let from = self.areas.partition_point(|area| area.row + MOST_MERGED <= first);
        let to = self.areas.partition_point(|area| area.row <= last);
        self.areas[from..to.max(from)].iter()
    }

    /// The area covering a cell, if any.
    pub fn at(&self, row: usize, column: usize) -> Option<Merge> {
        self.near(row, row).find(|area| area.covers(row, column)).copied()
    }

    /// The cell that stands for a cell: the top-left of the area
    /// covering it, or itself.
    pub fn anchor(&self, row: usize, column: usize) -> (usize, usize) {
        self.at(row, column).map_or((row, column), |area| (area.row, area.column))
    }

    /// Every area, by top row then left column.
    pub fn areas(&self) -> &[Merge] {
        &self.areas
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.areas.is_empty()
    }
}

impl Merges {
    /// A hit on a covered cell as a hit on its area's top-left cell.
    pub fn hit(&self, hit: crate::Hit) -> crate::Hit {
        match hit {
            crate::Hit::Cell { row, column } => {
                let (row, column) = self.anchor(row, column);
                crate::Hit::Cell { row, column }
            }
            other => other,
        }
    }
}

impl crate::GridLayout {
    /// Where a merged area sits in the view, from its top-left cell to
    /// its bottom-right one. It may lie outside the viewport.
    pub fn merged_rect(&self, view: &crate::Viewport, area: &Merge) -> Option<crate::Rect> {
        let first = self.cell_rect(view, area.row, area.column)?;
        let last_row = area.row + area.rows - 1;
        let last = self.cell_rect(view, last_row, area.column + area.columns - 1)?;
        Some(crate::Rect {
            x: first.x,
            y: first.y,
            width: (last.x + last.width - first.x).max(0.0),
            height: (last.y + last.height - first.y).max(0.0),
        })
    }
}
