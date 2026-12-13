// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::ops::Range;

use crate::Resized;

/// Prefix sums that can be updated in logarithmic time.
#[derive(Clone, Debug)]
struct Sums {
    tree: Vec<f64>,
}

impl Sums {
    fn new(sizes: &[f32]) -> Self {
        let mut tree = vec![0.0; sizes.len() + 1];
        for (index, size) in sizes.iter().enumerate() {
            let at = index + 1;
            tree[at] += f64::from(*size);
            let parent = at + at.isolate_lowest_one();
            if parent < tree.len() {
                tree[parent] += tree[at];
            }
        }
        Self { tree }
    }

    fn add(&mut self, index: usize, delta: f64) {
        let mut at = index + 1;
        while at < self.tree.len() {
            self.tree[at] += delta;
            at += at.isolate_lowest_one();
        }
    }

    /// The sum of the first `count` sizes.
    fn prefix(&self, count: usize) -> f64 {
        let mut at = count.min(self.tree.len() - 1);
        let mut sum = 0.0;
        while at > 0 {
            sum += self.tree[at];
            at -= at.isolate_lowest_one();
        }
        sum
    }

    /// The index of the item that contains `offset`.
    fn find(&self, offset: f64) -> usize {
        let mut at = 0;
        let mut rest = offset;
        let mut step = (self.tree.len() - 1).next_power_of_two();
        while step > 0 {
            let next = at + step;
            if next < self.tree.len() && self.tree[next] <= rest {
                at = next;
                rest -= self.tree[next];
            }
            step /= 2;
        }
        at
    }
}

/// One axis of a grid: the sizes of its rows or of its columns.
///
/// A uniform axis answers everything by arithmetic and holds no
/// per-item state, so a million equal rows cost nothing; items resized
/// one by one are kept as exceptions, so memory grows with them, not
/// with the axis. A variable axis keeps prefix sums.
#[derive(Clone, Debug)]
pub enum Axis {
    /// `count` items of one size, but for a few resized ones.
    Uniform {
        /// The number of items.
        count: usize,
        /// The size of each item not in `resized`.
        size: f32,
        /// The items with a size of their own.
        resized: Resized,
    },
    /// Items of their own sizes.
    Variable {
        /// Each item's size.
        sizes: Vec<f32>,
        /// Their prefix sums.
        sums: SumsBox,
    },
}

/// Opaque prefix sums of a variable axis.
#[doc(hidden)]
#[derive(Clone, Debug)]
pub struct SumsBox(Sums);

impl Axis {
    /// `count` items of one size; a negative size is zero.
    pub fn uniform(count: usize, size: f32) -> Self {
        Self::Uniform { count, size: size.max(0.0), resized: Resized::default() }
    }

    /// Items of the given sizes; a negative size is zero.
    pub fn variable(sizes: Vec<f32>) -> Self {
        let sizes: Vec<f32> = sizes.into_iter().map(|size| size.max(0.0)).collect();
        let sums = SumsBox(Sums::new(&sizes));
        Self::Variable { sizes, sums }
    }

    /// The number of items.
    pub fn count(&self) -> usize {
        match self {
            Self::Uniform { count, .. } => *count,
            Self::Variable { sizes, .. } => sizes.len(),
        }
    }

    /// The length of the whole axis.
    pub fn total(&self) -> f64 {
        self.offset(self.count())
    }

    /// One item's size; zero past the end.
    pub fn size(&self, index: usize) -> f32 {
        match self {
            Self::Uniform { count, size, resized } => {
                if index < *count {
                    resized.get(index).unwrap_or(*size)
                } else {
                    0.0
                }
            }
            Self::Variable { sizes, .. } => sizes.get(index).copied().unwrap_or(0.0),
        }
    }

    /// Where item `index` starts. `index == count` is the end.
    pub fn offset(&self, index: usize) -> f64 {
        match self {
            Self::Uniform { count, size, resized } => {
                let index = index.min(*count);
                index as f64 * f64::from(*size) + resized.before(index)
            }
            Self::Variable { sums, .. } => sums.0.prefix(index),
        }
    }

    /// The item that contains `offset`, clamped to the axis. `None`
    /// for an empty axis.
    pub fn index_at(&self, offset: f64) -> Option<usize> {
        let count = self.count();
        if count == 0 {
            return None;
        }
        let offset = offset.max(0.0);
        let index = match self {
            Self::Uniform { size, resized, .. } => uniform_index(offset, *size, resized, count),
            Self::Variable { sums, .. } => sums.0.find(offset),
        };
        Some(index.min(count - 1))
    }

    /// The items that intersect `[from, to)`; none for a span that
    /// starts at or past the end.
    pub fn range(&self, from: f64, to: f64) -> Range<usize> {
        if to <= from || from >= self.total() {
            return 0..0;
        }
        match (self.index_at(from), self.index_at(to)) {
            (Some(first), Some(last)) => {
                let end = if self.offset(last) < to { last + 1 } else { last };
                first..end.max(first)
            }
            _ => 0..0,
        }
    }

    /// Resizes one item. A uniform axis keeps the item as an
    /// exception, and becomes variable once more than an eighth of its
    /// items are, when the exceptions would take about as much memory
    /// as a size per item.
    pub fn set_size(&mut self, index: usize, size: f32) {
        let size = size.max(0.0);
        if index >= self.count() {
            return;
        }
        if let Self::Uniform { count, size: base, resized } = self {
            resized.set(index, size, *base);
            if resized.len() <= *count / 8 {
                return;
            }
            let mut sizes = vec![*base; *count];
            for (at, size) in resized.iter() {
                sizes[at] = size;
            }
            *self = Self::variable(sizes);
            return;
        }
        if let Self::Variable { sizes, sums } = self {
            sums.0.add(index, f64::from(size) - f64::from(sizes[index]));
            sizes[index] = size;
        }
    }
}

/// The last item of a uniform axis that starts at or before `offset`,
/// unclamped. With no resized items and a zero size, the first.
fn uniform_index(offset: f64, base: f32, resized: &Resized, count: usize) -> usize {
    let step = f64::from(base);
    let last = count.saturating_sub(1);
    match resized.last_starting_by(offset, base) {
        None if step > 0.0 => {
            let upper = resized.first_from(0).map_or(last, |first| first.saturating_sub(1));
            ((offset / step) as usize).min(upper)
        }
        None => 0,
        Some((index, start, size)) => {
            let end = start + f64::from(size);
            let upper = resized.first_from(index + 1).map_or(last, |next| next - 1);
            let found = if offset < end {
                index
            } else if step > 0.0 {
                let past = ((offset - end) / step) as usize;
                index.saturating_add(1).saturating_add(past).min(upper)
            } else {
                upper
            };
            found.max(index)
        }
    }
}
