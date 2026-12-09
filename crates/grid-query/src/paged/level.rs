// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! One level of a grouped query over a paged source: the top level's
//! groups, or the rows of one open group, by place in the level.

use std::collections::{BTreeMap, HashMap, HashSet};

use grid_core::{Count, RowId, Value};

use super::PagedRow;
use super::cache::row_bytes;

/// Where a page of a level's block goes.
#[derive(Clone, Copy)]
pub(in crate::paged) struct Put {
    pub block: usize,
    /// The first row asked, counted from the block's first.
    pub offset: usize,
    pub asked: usize,
    /// Rows in a block.
    pub size: usize,
}

/// One row of a level.
pub(in crate::paged) enum Entry {
    Group { key: Value, count: usize, aggregates: Vec<Value> },
    Data(PagedRow),
}

/// The rows of the top level or of one open group.
pub(in crate::paged) struct Level {
    pub path: Vec<Value>,
    /// What the source said of the level's size; for a group of data
    /// rows not answered yet, the group's own count.
    pub count: Option<Count>,
    /// Where the rows end, found by a page shorter than asked.
    pub end: Option<usize>,
    pub answered: bool,
    pub rows: BTreeMap<usize, Entry>,
    /// Blocks fetched since the rows last may have changed.
    pub fresh: HashSet<usize>,
    /// Blocks whose fetch failed, and when to ask again.
    pub failed: HashMap<usize, u64>,
    /// Blocks whose last fetch by key did not fit: asked by position.
    pub unkeyed: HashSet<usize>,
    /// Whether the level's rows have been laid out since it opened.
    pub laid: bool,
    /// Blocks fetched only in part since the rows last may have
    /// changed, and how many of their rows are in: the rest is asked.
    pub partial: HashMap<usize, usize>,
}

impl Level {
    pub fn new(path: Vec<Value>, count: Option<Count>) -> Self {
        let (rows, fresh, failed) = (BTreeMap::new(), HashSet::new(), HashMap::new());
        let unkeyed = HashSet::new();
        let (end, answered, laid) = (None, false, false);
        let partial = HashMap::new();
        Self { path, count, end, answered, rows, fresh, failed, unkeyed, laid, partial }
    }

    /// The ID of a loaded data row, by its place in the level.
    pub fn data_id(&self, index: usize) -> Option<RowId> {
        match self.rows.get(&index)? {
            Entry::Data(row) => Some(row.id),
            Entry::Group { .. } => None,
        }
    }

    /// How many of a block's rows are loaded and fetched since the
    /// rows last may have changed.
    pub fn fresh_rows(&self, block: usize, size: usize) -> usize {
        if !self.fresh.contains(&block) {
            return 0;
        }
        let first = block.saturating_mul(size);
        self.rows.range(first..first.saturating_add(size)).count()
    }

    pub fn loaded_end(&self) -> usize {
        self.rows.last_key_value().map_or(0, |(index, _)| index + 1)
    }

    /// How many rows to lay out: as many as known, and one more block
    /// while the end is not.
    pub fn len(&self, block: usize) -> usize {
        match (self.count, self.end) {
            (Some(Count::Exact(rows)), _) => rows,
            (_, Some(end)) => end,
            _ if !self.answered => 0,
            (Some(Count::AtLeast(rows)), None) => rows.max(self.loaded_end()).saturating_add(block),
            _ => self.loaded_end().saturating_add(block),
        }
    }

    pub fn is_exact(&self) -> bool {
        // A group of data rows not answered yet has its group's count.
        matches!(self.count, Some(Count::Exact(_))) || (self.answered && self.end.is_some())
    }

    /// Whether every row of the level is loaded and fetched since the
    /// rows last may have changed, so a row not among them is not in it.
    pub fn is_whole(&self, size: usize) -> bool {
        let Some(Count::Exact(rows)) = self.count else { return false };
        let size = size.max(1);
        self.rows.len() >= rows && (0..rows.div_ceil(size)).all(|block| self.fresh.contains(&block))
    }

    /// How many of a block's rows there are to fetch.
    pub fn expected(&self, block: usize, size: usize) -> usize {
        let first = block.saturating_mul(size);
        let end = match (self.count, self.end) {
            (Some(Count::Exact(rows)), _) | (_, Some(rows)) => rows,
            _ => usize::MAX,
        };
        end.saturating_sub(first).min(size)
    }

    pub fn drop_block(&mut self, block: usize, size: usize) {
        let first = block.saturating_mul(size);
        let keys: Vec<usize> =
            self.rows.range(first..first.saturating_add(size)).map(|(at, _)| *at).collect();
        for key in keys {
            self.rows.remove(&key);
        }
        self.fresh.remove(&block);
        self.partial.remove(&block);
    }

    /// Takes in a page of a block from its `offset`th row, and says
    /// where the data rows went, and whether the source gave no rows
    /// where its count says there are some. A block is current once it
    /// holds what the count says; a page shorter than that, as one
    /// sized by bytes, leaves the rest to be asked.
    pub fn put(
        &mut self,
        page: Put,
        rows: Vec<Entry>,
        count: Count,
    ) -> (Vec<(RowId, usize)>, bool) {
        let Put { block, offset, asked, size } = page;
        let start = block.saturating_mul(size);
        let from = start.saturating_add(offset);
        let got = rows.len();
        if offset == 0 {
            self.drop_block(block, size);
        } else {
            let stale: Vec<usize> =
                self.rows.range(from..start.saturating_add(size)).map(|(at, _)| *at).collect();
            for at in stale {
                self.rows.remove(&at);
            }
        }
        let mut placed = Vec::new();
        for (at, entry) in rows.into_iter().enumerate() {
            if let Entry::Data(row) = &entry {
                placed.push((row.id, from + at));
            }
            self.rows.insert(from + at, entry);
        }
        self.answered = true;
        self.count = Some(count);
        match count {
            Count::Exact(total) => {
                self.end = None;
                self.cut(total);
            }
            _ if got < asked => {
                let end = match self.end {
                    Some(end) if got == 0 => end.min(from),
                    _ => from + got,
                };
                self.end = Some(end);
                self.cut(end);
            }
            _ if self.end.is_some_and(|end| end < from + got) => self.end = None,
            _ => {}
        }
        self.failed.remove(&block);
        let have = offset.saturating_add(got);
        if have >= self.expected(block, size) {
            self.fresh.insert(block);
            self.partial.remove(&block);
        } else if got > 0 {
            self.partial.insert(block, have);
        }
        (placed, got == 0 && have < self.expected(block, size))
    }

    /// Lets go of every row, keeping what is known of the level.
    pub fn release(&mut self) {
        self.rows.clear();
        self.fresh.clear();
        self.partial.clear();
    }

    pub fn cut(&mut self, end: usize) {
        drop(self.rows.split_off(&end));
    }
}

/// Roughly what a level's row takes in memory.
pub(in crate::paged) fn entry_bytes(entry: &Entry) -> usize {
    match entry {
        Entry::Data(row) => row_bytes(row),
        Entry::Group { key, aggregates, .. } => {
            let values = std::iter::once(key).chain(aggregates);
            let data = PagedRow { id: RowId(0), values: Vec::new(), tree: None };
            row_bytes(&data) + values.map(super::cache::value_bytes).sum::<usize>()
        }
    }
}
