// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

/// The items of a uniform axis that have a size of their own, in
/// index order, with the running sum of how much each changes the
/// axis. Memory and work grow with these items, never with the axis.
#[derive(Clone, Debug, Default)]
pub struct Resized {
    /// Index and size, sorted by index, no index twice.
    items: Vec<(usize, f32)>,
    /// `after[j]`: the change to the axis's length from items `0..=j`.
    after: Vec<f64>,
}

impl Resized {
    /// How many items have a size of their own.
    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Whether every item has the axis's size.
    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (usize, f32)> + '_ {
        self.items.iter().copied()
    }

    /// An item's own size, if it has one.
    pub(crate) fn get(&self, index: usize) -> Option<f32> {
        let at = self.items.binary_search_by_key(&index, |(i, _)| *i).ok()?;
        Some(self.items[at].1)
    }

    /// The change to the axis's length from items before `index`.
    pub(crate) fn before(&self, index: usize) -> f64 {
        match self.items.partition_point(|(i, _)| *i < index) {
            0 => 0.0,
            at => self.after[at - 1],
        }
    }

    /// Gives an item its own size, or the axis's size back when
    /// `size == base`.
    pub(crate) fn set(&mut self, index: usize, size: f32, base: f32) {
        let from = match self.items.binary_search_by_key(&index, |(i, _)| *i) {
            Ok(at) if size == base => {
                self.items.remove(at);
                self.after.remove(at);
                at
            }
            Ok(at) => {
                self.items[at].1 = size;
                at
            }
            Err(_) if size == base => return,
            Err(at) => {
                self.items.insert(at, (index, size));
                self.after.insert(at, 0.0);
                at
            }
        };
        let mut sum = if from == 0 { 0.0 } else { self.after[from - 1] };
        for (item, after) in self.items[from..].iter().zip(&mut self.after[from..]) {
            sum += f64::from(item.1) - f64::from(base);
            *after = sum;
        }
    }

    /// The last item with its own size that starts at or before
    /// `offset`, as its index, its start and its size, for an axis of
    /// items `base` long.
    pub(crate) fn last_starting_by(&self, offset: f64, base: f32) -> Option<(usize, f64, f32)> {
        let start = |j: usize| {
            let before = if j == 0 { 0.0 } else { self.after[j - 1] };
            self.items[j].0 as f64 * f64::from(base) + before
        };
        // Starts grow with the index, since no size is negative.
        let (mut low, mut high) = (0, self.items.len());
        while low < high {
            let mid = low + (high - low) / 2;
            if start(mid) <= offset {
                low = mid + 1;
            } else {
                high = mid;
            }
        }
        let j = low.checked_sub(1)?;
        Some((self.items[j].0, start(j), self.items[j].1))
    }

    /// The index of the first item with its own size at or past
    /// `index`.
    pub(crate) fn first_from(&self, index: usize) -> Option<usize> {
        let at = self.items.partition_point(|(i, _)| *i < index);
        self.items.get(at).map(|(i, _)| *i)
    }
}
