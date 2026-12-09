// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! One level of a grouped query over a paged source: the top level's
//! groups, or the rows of one open group, by place in the level.

use std::collections::{BTreeMap, HashMap, HashSet};

use grid_core::{Count, RowId, Value};

use super::PagedRow;
use super::cache::row_bytes;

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
}

impl Level {
    pub fn new(path: Vec<Value>, count: Option<Count>) -> Self {
        let (rows, fresh, failed) = (BTreeMap::new(), HashSet::new(), HashMap::new());
        let unkeyed = HashSet::new();
        let (end, answered, laid) = (None, false, false);
        Self { path, count, end, answered, rows, fresh, failed, unkeyed, laid }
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
            let data = PagedRow { id: RowId(0), values: Vec::new() };
            row_bytes(&data) + values.map(super::cache::value_bytes).sum::<usize>()
        }
    }
}
