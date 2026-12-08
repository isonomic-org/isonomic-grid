// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

/// Items a chunk holds before it splits in two.
const SPLIT: usize = 512;

/// The items of a uniform axis that have a size of their own, in
/// index order, with the running sum of how much each changes the
/// axis. Memory and work grow with these items, never with the axis.
///
/// The items are kept in chunks of at most 512, each with its own
/// running sums, and the chunks with theirs; a chunk that shrinks to
/// a quarter of that joins a neighbor. One resize among `k` resized
/// items so touches one chunk and the chunk sums, a few hundred
/// entries plus about `k / 64`, never all `k`.
#[derive(Clone, Debug, Default)]
pub struct Resized {
    /// Chunks in index order, none empty.
    chunks: Vec<Chunk>,
    /// `before[c]`: the change to the axis's length from chunks `0..c`.
    before: Vec<f64>,
    /// How many items have a size of their own.
    len: usize,
    /// Entries written by resizes so far.
    touched: usize,
}

#[derive(Clone, Debug, Default)]
struct Chunk {
    /// Index and size, sorted by index, no index twice.
    items: Vec<(usize, f32)>,
    /// `after[j]`: the change from items `0..=j` of this chunk.
    after: Vec<f64>,
}

impl Chunk {
    fn first(&self) -> usize {
        self.items[0].0
    }

    fn last(&self) -> usize {
        self.items[self.items.len() - 1].0
    }

    fn delta(&self) -> f64 {
        self.after.last().copied().unwrap_or(0.0)
    }

    /// The change from items of this chunk before `j`.
    fn before(&self, j: usize) -> f64 {
        if j == 0 { 0.0 } else { self.after[j - 1] }
    }

    /// Recomputes the running sums; returns the entries written.
    fn sum(&mut self, base: f32) -> usize {
        self.after.resize(self.items.len(), 0.0);
        let mut sum = 0.0;
        for (item, after) in self.items.iter().zip(&mut self.after) {
            sum += f64::from(item.1) - f64::from(base);
            *after = sum;
        }
        self.items.len()
    }
}

impl Resized {
    /// How many items have a size of their own.
    pub fn len(&self) -> usize {
        self.len
    }

    /// Whether every item has the axis's size.
    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    /// How many entries resizes have written so far: a measure of
    /// their work that does not need a clock.
    pub fn touched(&self) -> usize {
        self.touched
    }

    pub(crate) fn iter(&self) -> impl Iterator<Item = (usize, f32)> + '_ {
        self.chunks.iter().flat_map(|chunk| chunk.items.iter().copied())
    }

    /// The first chunk whose last item is at or past `index`.
    fn chunk_holding(&self, index: usize) -> usize {
        self.chunks.partition_point(|chunk| chunk.last() < index)
    }

    /// An item's own size, if it has one.
    pub(crate) fn get(&self, index: usize) -> Option<f32> {
        let chunk = self.chunks.get(self.chunk_holding(index))?;
        let at = chunk.items.binary_search_by_key(&index, |(i, _)| *i).ok()?;
        Some(chunk.items[at].1)
    }

    /// The change to the axis's length from items before `index`.
    pub(crate) fn before(&self, index: usize) -> f64 {
        match self.chunks.partition_point(|chunk| chunk.first() < index) {
            0 => 0.0,
            c => {
                let chunk = &self.chunks[c - 1];
                let j = chunk.items.partition_point(|(i, _)| *i < index);
                self.before[c - 1] + chunk.before(j)
            }
        }
    }

    /// Gives an item its own size, or the axis's size back when
    /// `size == base`.
    pub(crate) fn set(&mut self, index: usize, size: f32, base: f32) {
        if self.chunks.is_empty() {
            if size == base {
                return;
            }
            let mut chunk = Chunk { items: vec![(index, size)], after: Vec::new() };
            self.touched += chunk.sum(base);
            self.chunks.push(chunk);
            self.len = 1;
            self.sum_chunks(0);
            return;
        }
        let c = self.chunk_holding(index).min(self.chunks.len() - 1);
        let chunk = &mut self.chunks[c];
        match chunk.items.binary_search_by_key(&index, |(i, _)| *i) {
            Ok(at) if size == base => {
                chunk.items.remove(at);
                self.len -= 1;
            }
            Ok(at) => chunk.items[at].1 = size,
            Err(_) if size == base => return,
            Err(at) => {
                chunk.items.insert(at, (index, size));
                self.len += 1;
            }
        }
        let c = if chunk.items.len() > SPLIT {
            let items = chunk.items.split_off(chunk.items.len() / 2);
            self.chunks.insert(c + 1, Chunk { items, after: Vec::new() });
            self.touched += self.chunks[c + 1].sum(base);
            c
        } else if chunk.items.len() < SPLIT / 4 {
            self.join(c)
        } else {
            c
        };
        if let Some(chunk) = self.chunks.get_mut(c) {
            self.touched += chunk.sum(base);
        }
        self.sum_chunks(c);
    }

    /// Joins the small chunk `c` to a neighbor it fits in, or drops it
    /// when empty; returns the chunk that now holds its items.
    fn join(&mut self, c: usize) -> usize {
        let len = self.chunks[c].items.len();
        let fits = |other: &Chunk| other.items.len() + len <= SPLIT;
        if len == 0 {
            self.chunks.remove(c);
            c.min(self.chunks.len().saturating_sub(1))
        } else if self.chunks.get(c + 1).is_some_and(fits) {
            let next = self.chunks.remove(c + 1);
            self.touched += next.items.len();
            self.chunks[c].items.extend(next.items);
            c
        } else if c > 0 && fits(&self.chunks[c - 1]) {
            let chunk = self.chunks.remove(c);
            self.touched += chunk.items.len();
            self.chunks[c - 1].items.extend(chunk.items);
            c - 1
        } else {
            c
        }
    }

    /// Recomputes the chunk sums from chunk `from` on.
    fn sum_chunks(&mut self, from: usize) {
        self.before.resize(self.chunks.len(), 0.0);
        let mut sum = match from {
            0 => 0.0,
            c => self.before[c - 1] + self.chunks[c - 1].delta(),
        };
        for (chunk, before) in self.chunks[from..].iter().zip(&mut self.before[from..]) {
            *before = sum;
            sum += chunk.delta();
        }
        self.touched += self.chunks.len().saturating_sub(from);
    }

    /// The last item with its own size that starts at or before
    /// `offset`, as its index, its start and its size, for an axis of
    /// items `base` long.
    pub(crate) fn last_starting_by(&self, offset: f64, base: f32) -> Option<(usize, f64, f32)> {
        let start = |c: usize, j: usize| {
            let chunk = &self.chunks[c];
            chunk.items[j].0 as f64 * f64::from(base) + self.before[c] + chunk.before(j)
        };
        // Starts grow with the index, since no size is negative.
        let c = last_true(self.chunks.len(), |c| start(c, 0) <= offset)?;
        let j = last_true(self.chunks[c].items.len(), |j| start(c, j) <= offset)?;
        let (index, size) = self.chunks[c].items[j];
        Some((index, start(c, j), size))
    }

    /// The index of the first item with its own size at or past
    /// `index`.
    pub(crate) fn first_from(&self, index: usize) -> Option<usize> {
        let chunk = self.chunks.get(self.chunk_holding(index))?;
        let at = chunk.items.partition_point(|(i, _)| *i < index);
        chunk.items.get(at).map(|(i, _)| *i)
    }
}

/// The last of `0..len` for which `holds` is true, when it is true for
/// a prefix and false after.
fn last_true(len: usize, holds: impl Fn(usize) -> bool) -> Option<usize> {
    let (mut low, mut high) = (0, len);
    while low < high {
        let mid = low + (high - low) / 2;
        if holds(mid) {
            low = mid + 1;
        } else {
            high = mid;
        }
    }
    low.checked_sub(1)
}
