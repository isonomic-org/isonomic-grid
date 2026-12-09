// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Loaded rows, in blocks of a fixed number of rows, with a count of
//! the rows and bytes held so the oldest can be let go.

use std::collections::HashMap;

use grid_core::{RowId, TreePlace, Value};

/// One loaded row.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PagedRow {
    /// The row's stable ID.
    pub id: RowId,
    /// One value per column of the schema, in order.
    pub values: Vec<Value>,
    /// Where it sits, when the query is a tree.
    pub tree: Option<TreePlace>,
}

struct Block {
    /// The block's rows from its first; fewer than a block's worth
    /// while the rest is still to come, or at the end of the rows.
    rows: Vec<PagedRow>,
    /// When the block was last wanted, on the cache's own counter.
    used: u64,
    /// The rows may have changed at the source; they show until
    /// fetched again.
    stale: bool,
    bytes: usize,
}

/// Roughly what a value takes in memory.
pub(super) fn value_bytes(value: &Value) -> usize {
    let heap = match value {
        Value::Text(text) | Value::Json(text) | Value::Custom(text) => text.len(),
        Value::Bytes(bytes) => bytes.len(),
        Value::Choices(choices) => choices.len() * size_of::<u32>(),
        _ => 0,
    };
    size_of::<Value>() + heap
}

pub(super) fn row_bytes(row: &PagedRow) -> usize {
    size_of::<PagedRow>() + row.values.iter().map(value_bytes).sum::<usize>()
}

pub(super) struct Cache {
    block_rows: usize,
    blocks: HashMap<usize, Block>,
    /// Where each loaded row is.
    ids: HashMap<RowId, usize>,
    rows: usize,
    bytes: usize,
    /// One past the last loaded position.
    loaded_end: usize,
    tick: u64,
}

impl Cache {
    pub fn new(block_rows: usize) -> Self {
        Self {
            block_rows: block_rows.max(1),
            blocks: HashMap::new(),
            ids: HashMap::new(),
            rows: 0,
            bytes: 0,
            loaded_end: 0,
            tick: 0,
        }
    }

    pub fn rows(&self) -> usize {
        self.rows
    }

    pub fn bytes(&self) -> usize {
        self.bytes
    }

    pub fn is_empty(&self) -> bool {
        self.blocks.is_empty()
    }

    pub fn loaded_end(&self) -> usize {
        self.loaded_end
    }

    pub fn row(&self, position: usize) -> Option<&PagedRow> {
        self.blocks.get(&(position / self.block_rows))?.rows.get(position % self.block_rows)
    }

    /// The loaded rows' positions, in order.
    pub fn positions(&self) -> Vec<usize> {
        let mut blocks: Vec<(usize, usize)> =
            self.blocks.iter().map(|(index, block)| (*index, block.rows.len())).collect();
        blocks.sort_unstable();
        let size = self.block_rows;
        blocks
            .into_iter()
            .flat_map(|(index, rows)| (0..rows).map(move |i| index * size + i))
            .collect()
    }

    /// Where a row is, if it is loaded.
    pub fn position_of(&self, id: RowId) -> Option<usize> {
        let position = *self.ids.get(&id)?;
        (self.row(position)?.id == id).then_some(position)
    }

    /// How many of a block's rows are loaded.
    pub fn have(&self, block: usize) -> usize {
        self.blocks.get(&block).map_or(0, |block| block.rows.len())
    }

    pub fn is_stale(&self, block: usize) -> bool {
        self.blocks.get(&block).is_some_and(|block| block.stale)
    }

    /// Notes that a block is wanted now.
    pub fn touch(&mut self, block: usize) {
        self.tick += 1;
        if let Some(block) = self.blocks.get_mut(&block) {
            block.used = self.tick;
        }
    }

    /// Sets a loaded cell and gives back what it held.
    pub fn set(&mut self, position: usize, column: usize, value: Value) -> Option<Value> {
        let block = self.blocks.get_mut(&(position / self.block_rows))?;
        let cell = block.rows.get_mut(position % self.block_rows)?.values.get_mut(column)?;
        let (before, after) = (value_bytes(cell), value_bytes(&value));
        let old = std::mem::replace(cell, value);
        block.bytes = block.bytes - before + after;
        self.bytes = self.bytes - before + after;
        Some(old)
    }

    fn remove(&mut self, index: usize) {
        let Some(block) = self.blocks.remove(&index) else { return };
        self.forget(index, &block.rows, 0);
        self.rows -= block.rows.len();
        self.bytes -= block.bytes;
    }

    /// Drops the places of a block's rows from `from` on.
    fn forget(&mut self, index: usize, rows: &[PagedRow], from: usize) {
        for (offset, row) in rows.iter().enumerate().skip(from) {
            let position = index * self.block_rows + offset;
            if self.ids.get(&row.id) == Some(&position) {
                self.ids.remove(&row.id);
            }
        }
    }

    fn measure(&mut self) {
        let block_rows = self.block_rows;
        self.loaded_end = self
            .blocks
            .iter()
            .filter(|(_, block)| !block.rows.is_empty())
            .map(|(index, block)| index * block_rows + block.rows.len())
            .max()
            .unwrap_or(0);
    }

    /// Puts rows into a block from `offset` on. From the block's
    /// first row they replace what it held; further in they must
    /// follow the rows it has, or they are dropped. Says whether they
    /// were kept.
    pub fn put(&mut self, index: usize, offset: usize, mut rows: Vec<PagedRow>) -> bool {
        rows.truncate(self.block_rows.saturating_sub(offset));
        if offset == 0 {
            self.remove(index);
        } else if self.have(index) != offset || self.is_stale(index) {
            return false;
        }
        self.tick += 1;
        let tick = self.tick;
        let added: usize = rows.iter().map(row_bytes).sum();
        for (at, row) in rows.iter().enumerate() {
            self.ids.insert(row.id, index * self.block_rows + offset + at);
        }
        self.rows += rows.len();
        self.bytes += added;
        let block = self.blocks.entry(index).or_insert(Block {
            rows: Vec::new(),
            used: tick,
            stale: false,
            bytes: 0,
        });
        block.used = tick;
        block.bytes += added;
        block.rows.append(&mut rows);
        self.measure();
        true
    }

    /// Drops every row at `end` and after.
    pub fn truncate(&mut self, end: usize) {
        if self.loaded_end <= end {
            return;
        }
        let last = end / self.block_rows;
        let beyond: Vec<usize> =
            self.blocks.keys().copied().filter(|index| *index > last).collect();
        for index in beyond {
            self.remove(index);
        }
        let keep = end % self.block_rows;
        if let Some(mut block) = self.blocks.remove(&last) {
            if block.rows.len() > keep {
                self.forget(last, &block.rows, keep);
                let dropped: usize = block.rows[keep..].iter().map(row_bytes).sum();
                self.rows -= block.rows.len() - keep;
                self.bytes -= dropped;
                block.bytes -= dropped;
                block.rows.truncate(keep);
            }
            self.blocks.insert(last, block);
        }
        self.measure();
    }

    /// Lets go of the blocks used longest ago until the rows and bytes
    /// held fit, never one that `keep` names.
    pub fn evict(&mut self, max_rows: usize, max_bytes: usize, keep: impl Fn(usize) -> bool) {
        if self.rows <= max_rows && self.bytes <= max_bytes {
            return;
        }
        let mut oldest: Vec<(u64, usize)> = self
            .blocks
            .iter()
            .filter(|(index, _)| !keep(**index))
            .map(|(index, block)| (block.used, *index))
            .collect();
        oldest.sort_unstable();
        for (_, index) in oldest {
            if self.rows <= max_rows && self.bytes <= max_bytes {
                break;
            }
            self.remove(index);
        }
        self.measure();
    }

    /// The rows may have changed at the source: drops the blocks
    /// `keep` does not name and marks the rest to be fetched again.
    pub fn stale(&mut self, keep: impl Fn(usize) -> bool) {
        let unkept: Vec<usize> =
            self.blocks.keys().copied().filter(|index| !keep(*index)).collect();
        for index in unkept {
            self.remove(index);
        }
        for block in self.blocks.values_mut() {
            block.stale = true;
        }
        self.measure();
    }

    pub fn clear(&mut self) {
        self.blocks.clear();
        self.ids.clear();
        self.rows = 0;
        self.bytes = 0;
        self.loaded_end = 0;
    }
}
