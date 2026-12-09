// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rows of a grouped query over a paged source. Each level, the
//! top one and the rows of every open group, is fetched by its path of
//! group keys and windowed in blocks, as flat rows are. The levels are
//! laid out one after another into view rows; a group that is closed
//! has no level, so closing it drops its rows.

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;

use grid_core::{Count, Expansion, PageRequest, RequestId, RowId, Value};

use super::PagedRow;
use super::cache::row_bytes;

/// A group's header in a grouped paged view.
#[derive(Clone, Debug, PartialEq)]
pub struct PagedGroup {
    /// Nesting level; the top level is 0.
    pub depth: usize,
    /// The group keys from the top level down to this group.
    pub path: Vec<Value>,
    /// How many data rows the group holds, open or not.
    pub count: usize,
    /// The query's aggregates over the group, in order.
    pub aggregates: Vec<Value>,
    /// Whether the group's rows follow.
    pub open: bool,
}

/// One row of a level.
pub(super) enum Entry {
    Group { key: Value, count: usize, aggregates: Vec<Value> },
    Data(PagedRow),
}

/// The rows of the top level or of one open group.
pub(super) struct Level {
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
}

impl Level {
    fn new(path: Vec<Value>, count: Option<Count>) -> Self {
        let (rows, fresh, failed) = (BTreeMap::new(), HashSet::new(), HashMap::new());
        let unkeyed = HashSet::new();
        Self { path, count, end: None, answered: false, rows, fresh, failed, unkeyed }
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

    fn loaded_end(&self) -> usize {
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

    fn is_exact(&self) -> bool {
        // A group of data rows not answered yet has its group's count.
        matches!(self.count, Some(Count::Exact(_))) || (self.answered && self.end.is_some())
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

    fn drop_block(&mut self, block: usize, size: usize) {
        let first = block.saturating_mul(size);
        let keys: Vec<usize> =
            self.rows.range(first..first.saturating_add(size)).map(|(at, _)| *at).collect();
        for key in keys {
            self.rows.remove(&key);
        }
        self.fresh.remove(&block);
    }

    fn cut(&mut self, end: usize) {
        drop(self.rows.split_off(&end));
    }
}

/// A run of view rows that come from one level.
#[derive(Clone, Copy)]
struct Seg {
    level: usize,
    start: usize,
    len: usize,
    first: usize,
}

/// A fetch waiting for its answer: which level and block.
pub(super) struct GroupFetch {
    pub path: Vec<Value>,
    pub block: usize,
    pub asked: usize,
    /// How the rows are asked for: by position, or next to a row.
    pub page: PageRequest,
}

/// Every level of a grouped query, laid out.
pub(super) struct Tree {
    /// How many columns the rows are grouped by.
    pub depth: usize,
    pub block: usize,
    /// The top level first.
    pub levels: Vec<Level>,
    segs: Vec<Seg>,
    /// Levels not answered and holding no rows yet, by the view row
    /// they would start at.
    pending: Vec<(usize, usize)>,
    lines: usize,
    /// The view's totals, from the top level's last page.
    pub totals: Vec<Value>,
    pub fetches: HashMap<RequestId, GroupFetch>,
    /// The blocks last wanted, by level.
    pub wanted: Vec<(usize, usize)>,
    /// How many of the blocks wanted are of the rows shown.
    pub shown: usize,
}

impl Tree {
    pub fn new(depth: usize, block: usize) -> Self {
        Self {
            depth,
            block: block.max(1),
            levels: vec![Level::new(Vec::new(), None)],
            segs: Vec::new(),
            pending: Vec::new(),
            lines: 0,
            totals: Vec::new(),
            fetches: HashMap::new(),
            wanted: Vec::new(),
            shown: 0,
        }
    }

    pub fn find(&self, path: &[Value]) -> Option<usize> {
        self.levels.iter().position(|level| Value::same_path(&level.path, path))
    }

    pub fn answered(&self) -> bool {
        self.levels[0].answered
    }

    /// Whether a fetch waits, or a wanted block failed and waits to
    /// be asked again.
    pub fn is_loading(&self) -> bool {
        let failed = |(level, block): &(usize, usize)| {
            self.levels.get(*level).is_some_and(|level| level.failed.contains_key(block))
        };
        !self.fetches.is_empty() || !self.answered() || self.wanted.iter().any(failed)
    }

    /// How many view rows there are, group rows included.
    pub fn lines(&self) -> usize {
        self.lines
    }

    pub fn count(&self) -> Count {
        if !self.answered() {
            Count::Unknown
        } else if self.levels.iter().all(Level::is_exact) {
            Count::Exact(self.lines)
        } else {
            Count::AtLeast(self.lines)
        }
    }

    /// Lays the levels out again after they changed.
    pub fn rebuild(&mut self) {
        let mut segs = Vec::new();
        let mut pending = Vec::new();
        let mut line = 0;
        self.walk(0, &mut line, &mut segs, &mut pending);
        (self.segs, self.pending, self.lines) = (segs, pending, line);
    }

    fn walk(
        &self,
        level: usize,
        line: &mut usize,
        segs: &mut Vec<Seg>,
        pending: &mut Vec<(usize, usize)>,
    ) {
        let at = &self.levels[level];
        let len = at.len(self.block);
        if !at.answered && len == 0 {
            pending.push((level, *line));
        }
        let mut start = 0;
        let push = |segs: &mut Vec<Seg>, line: &mut usize, end: usize, start: usize| {
            if end > start {
                segs.push(Seg { level, start, len: end - start, first: *line });
                *line = line.saturating_add(end - start);
            }
        };
        if at.path.len() < self.depth {
            for (index, entry) in at.rows.range(..len) {
                let Entry::Group { key, .. } = entry else { continue };
                let path: Vec<Value> = at.path.iter().chain([key]).cloned().collect();
                let Some(child) = self.find(&path) else { continue };
                push(segs, line, index + 1, start);
                start = index + 1;
                self.walk(child, line, segs, pending);
            }
        }
        push(segs, line, len, start);
    }

    /// The level and index of a view row.
    fn locate(&self, line: usize) -> Option<(usize, usize)> {
        let after = self.segs.partition_point(|seg| seg.first <= line);
        let seg = self.segs.get(after.checked_sub(1)?)?;
        (line < seg.first.saturating_add(seg.len))
            .then(|| (seg.level, seg.start + (line - seg.first)))
    }

    fn line_of(&self, level: usize, index: usize) -> Option<usize> {
        let seg = self.segs.iter().find(|seg| {
            seg.level == level && seg.start <= index && index < seg.start.saturating_add(seg.len)
        })?;
        Some(seg.first + (index - seg.start))
    }

    fn entry(&self, line: usize) -> Option<(&Level, usize, &Entry)> {
        let (level, index) = self.locate(line)?;
        let level = &self.levels[level];
        Some((level, index, level.rows.get(&index)?))
    }

    pub fn row(&self, line: usize) -> Option<&PagedRow> {
        match self.entry(line)? {
            (_, _, Entry::Data(row)) => Some(row),
            _ => None,
        }
    }

    pub fn group(&self, line: usize) -> Option<PagedGroup> {
        let (level, _, Entry::Group { key, count, aggregates }) = self.entry(line)? else {
            return None;
        };
        let path: Vec<Value> = level.path.iter().chain([key]).cloned().collect();
        let open = self.find(&path).is_some();
        let (depth, count, aggregates) = (level.path.len(), *count, aggregates.clone());
        Some(PagedGroup { depth, path, count, aggregates, open })
    }

    pub fn is_fresh(&self, line: usize) -> bool {
        self.entry(line)
            .is_some_and(|(level, index, _)| level.fresh.contains(&(index / self.block)))
    }

    pub fn position_of(&self, id: RowId) -> Option<usize> {
        self.levels.iter().enumerate().find_map(|(at, level)| {
            let found = level.rows.iter().find_map(|(index, entry)| match entry {
                Entry::Data(row) if row.id == id => Some(*index),
                _ => None,
            })?;
            self.line_of(at, found)
        })
    }

    /// The view rows of every loaded data row, in order.
    pub fn data_positions(&self) -> Vec<usize> {
        let mut positions: Vec<usize> = (self.levels.iter().enumerate())
            .flat_map(|(at, level)| {
                let data = level.rows.iter().filter(|(_, entry)| matches!(entry, Entry::Data(_)));
                data.filter_map(move |(index, _)| self.line_of(at, *index))
            })
            .collect();
        positions.sort_unstable();
        positions
    }

    pub fn cached_rows(&self) -> usize {
        self.levels.iter().map(|level| level.rows.len()).sum()
    }

    pub fn cached_bytes(&self) -> usize {
        let bytes = |entry: &Entry| match entry {
            Entry::Data(row) => row_bytes(row),
            Entry::Group { aggregates, .. } => 64 + 32 * aggregates.len(),
        };
        self.levels.iter().flat_map(|level| level.rows.values()).map(bytes).sum()
    }

    /// The blocks the view rows want, those shown first, then the
    /// margin, then levels not answered whose place is among them.
    pub fn want(&mut self, shown: Range<usize>, margin: Range<usize>) {
        let mut wanted: Vec<(usize, usize)> = Vec::new();
        if !self.answered() {
            wanted.push((0, 0));
        }
        for lines in [shown.clone(), margin.clone()] {
            for seg in &self.segs {
                let from = lines.start.max(seg.first);
                let to = lines.end.min(seg.first.saturating_add(seg.len));
                if from >= to {
                    continue;
                }
                let first = (seg.start + (from - seg.first)) / self.block;
                let last = (seg.start + (to - 1 - seg.first)) / self.block;
                wanted.extend((first..=last).map(|block| (seg.level, block)));
            }
            for (level, line) in &self.pending {
                if (lines.start..=lines.end).contains(line) {
                    wanted.push((*level, 0));
                }
            }
            if lines == shown {
                let mut seen = HashSet::new();
                self.shown = wanted.iter().filter(|want| seen.insert(**want)).count();
            }
        }
        let mut seen = HashSet::new();
        wanted.retain(|want| seen.insert(*want));
        self.wanted = wanted;
    }

    /// Opens and closes levels to match the expansion: a closed group
    /// loses its rows and its groups' rows, an open one gets a level
    /// to fetch.
    pub fn expand(&mut self, expansion: &Expansion) {
        let open = |path: &[Value]| (1..=path.len()).all(|end| expansion.is_open(&path[..end]));
        self.levels.retain(|level| level.path.is_empty() || open(&level.path));
        // Levels moved: what was wanted is worked out again.
        self.wanted.clear();
        let (mut add, mut counts) = (Vec::new(), Vec::new());
        for level in &self.levels {
            if level.path.len() >= self.depth {
                continue;
            }
            for entry in level.rows.values() {
                let Entry::Group { key, count, .. } = entry else { continue };
                let path: Vec<Value> = level.path.iter().chain([key]).cloned().collect();
                match self.find(&path) {
                    None if open(&path) => add.push(self.child(path, *count)),
                    // Not answered yet: the group's count stands.
                    Some(child) if !self.levels[child].answered => {
                        counts.push((child, self.child(path, *count).count));
                    }
                    _ => {}
                }
            }
        }
        for (child, count) in counts {
            self.levels[child].count = count;
        }
        self.levels.extend(add);
        self.rebuild();
    }

    fn child(&self, path: Vec<Value>, count: usize) -> Level {
        // A group of data rows holds as many as its count says; a
        // group of groups is not known until it is asked.
        let known = (path.len() == self.depth).then_some(Count::Exact(count));
        Level::new(path, known)
    }

    /// Takes in a page of one level's block.
    pub fn put(&mut self, at: usize, fetch: &GroupFetch, rows: Vec<Entry>, count: Count) {
        let size = self.block;
        let level = &mut self.levels[at];
        let start = fetch.block.saturating_mul(size);
        let got = rows.len();
        level.drop_block(fetch.block, size);
        for (offset, entry) in rows.into_iter().enumerate() {
            level.rows.insert(start + offset, entry);
        }
        level.answered = true;
        level.count = Some(count);
        match count {
            Count::Exact(total) => {
                level.end = None;
                level.cut(total);
            }
            _ if got < fetch.asked => {
                let end = match level.end {
                    Some(end) if got == 0 => end.min(start),
                    _ => start + got,
                };
                level.end = Some(end);
                level.cut(end);
            }
            _ if level.end.is_some_and(|end| end < start + got) => level.end = None,
            _ => {}
        }
        level.fresh.insert(fetch.block);
        level.failed.remove(&fetch.block);
    }

    /// Fetches every block again; the rows stay until they arrive.
    pub fn reload(&mut self) {
        for level in &mut self.levels {
            level.fresh.clear();
            level.failed.clear();
            level.unkeyed.clear();
            level.end = None;
        }
    }

    /// Drops data blocks not wanted while more rows are held than the
    /// budget allows. Group rows stay: the layout stands on them.
    pub fn evict(&mut self, max_rows: usize) {
        // With nothing known to be wanted, nothing is known to spare.
        if self.wanted.is_empty() || self.cached_rows() <= max_rows {
            return;
        }
        let size = self.block;
        for (at, level) in self.levels.iter_mut().enumerate() {
            if level.path.len() < self.depth {
                continue;
            }
            let blocks: HashSet<usize> = level.rows.keys().map(|index| index / size).collect();
            for block in blocks {
                if !self.wanted.contains(&(at, block)) {
                    level.drop_block(block, size);
                }
            }
        }
    }
}
