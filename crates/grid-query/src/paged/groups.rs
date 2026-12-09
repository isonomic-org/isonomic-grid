// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The rows of a grouped query over a paged source. Each level, the
//! top one and the rows of every open group, is fetched by its path of
//! group keys and windowed in blocks, as flat rows are. The levels are
//! laid out one after another into view rows; a group that is closed
//! has no level, so closing it drops its rows.

use std::collections::{HashMap, HashSet};
use std::ops::Range;

use grid_core::{Count, Expansion, PageRequest, RequestId, RowId, Value, path_hash};

use super::PagedRow;
pub(super) use super::level::{Entry, Level, Put, entry_bytes};

/// A group's header in a grouped paged view.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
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
    /// The first row asked, counted from the block's first.
    pub offset: usize,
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
    /// Each level's place in `levels`, by the hash of its path.
    index: HashMap<u64, Vec<usize>>,
    segs: Vec<Seg>,
    /// Each level's segments, by place in `segs`, in order.
    by_level: Vec<Vec<usize>>,
    /// Where each loaded data row is: its level and its place there.
    pub ids: HashMap<RowId, (usize, usize)>,
    /// Levels not answered and holding no rows yet, by the view row
    /// they would start at, in order of that row.
    pending: Vec<(usize, usize)>,
    lines: usize,
    /// The view's totals, from the top level's last page.
    pub totals: Vec<Value>,
    pub fetches: HashMap<RequestId, GroupFetch>,
    /// The blocks last wanted, by level.
    pub wanted: Vec<(usize, usize)>,
    /// How many of the blocks wanted are of the rows shown.
    pub shown: usize,
    /// Group rows came since levels were last pruned.
    regrouped: bool,
    /// The last view row the view reaches, shown or in the margin,
    /// whether laid out yet or not.
    pub horizon: usize,
}

/// A group row's path: its level's path and its key.
fn child_path(level: &Level, key: &Value) -> Vec<Value> {
    level.path.iter().chain([key]).cloned().collect()
}

impl Tree {
    pub fn new(depth: usize, block: usize) -> Self {
        let mut tree = Self {
            depth,
            block: block.max(1),
            levels: vec![Level::new(Vec::new(), None)],
            index: HashMap::new(),
            segs: Vec::new(),
            by_level: Vec::new(),
            ids: HashMap::new(),
            pending: Vec::new(),
            lines: 0,
            totals: Vec::new(),
            fetches: HashMap::new(),
            wanted: Vec::new(),
            shown: 0,
            regrouped: false,
            horizon: 0,
        };
        tree.reindex();
        tree
    }

    fn reindex(&mut self) {
        self.index.clear();
        for (at, level) in self.levels.iter().enumerate() {
            self.index.entry(path_hash(&level.path)).or_default().push(at);
        }
    }

    pub fn find(&self, path: &[Value]) -> Option<usize> {
        let bucket = self.index.get(&path_hash(path))?;
        bucket.iter().copied().find(|at| Value::same_path(&self.levels[*at].path, path))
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
        let mut out = Walk::default();
        let mut line = 0;
        self.walk(0, &mut line, &mut out);
        (self.segs, self.pending, self.lines) = (out.segs, out.pending, line);
        for level in out.laid {
            self.levels[level].laid = true;
        }
        // A level the layout no longer reaches, as that of a group gone
        // from its level's rows, lets its rows go: it is fetched again
        // if its group comes back into view.
        let mut reached = vec![false; self.levels.len()];
        for level in out.reached {
            reached[level] = true;
        }
        for (level, reached) in self.levels.iter_mut().zip(reached) {
            if !reached {
                level.release();
            }
        }
        self.by_level = vec![Vec::new(); self.levels.len()];
        for (at, seg) in self.segs.iter().enumerate() {
            self.by_level[seg.level].push(at);
        }
        self.ids.clear();
        for (at, level) in self.levels.iter().enumerate() {
            for (index, entry) in &level.rows {
                if let Entry::Data(row) = entry {
                    self.ids.insert(row.id, (at, *index));
                }
            }
        }
    }

    fn walk(&self, level: usize, line: &mut usize, out: &mut Walk) {
        let at = &self.levels[level];
        let len = at.len(self.block);
        out.reached.push(level);
        if !at.answered && len == 0 {
            out.pending.push((level, *line));
            return;
        }
        // A group of groups just opened shows when the groups of
        // groups open under it have their first rows too, so that
        // its rows come in at once, not level by level.
        if level > 0 && !at.laid && at.path.len() < self.depth {
            let mut waiting = Vec::new();
            self.unanswered(level, *line, &mut waiting);
            if !waiting.is_empty() {
                out.pending.extend(waiting.into_iter().map(|child| (child, *line)));
                // Held back, its levels and the rows they hold stay.
                self.reach(level, &mut out.reached);
                return;
            }
        }
        out.laid.push(level);
        let mut start = 0;
        let push = |out: &mut Walk, line: &mut usize, end: usize, start: usize| {
            if end > start {
                out.segs.push(Seg { level, start, len: end - start, first: *line });
                *line = line.saturating_add(end - start);
            }
        };
        if at.path.len() < self.depth {
            for (index, entry) in at.rows.range(..len) {
                let Entry::Group { key, .. } = entry else { continue };
                let Some(child) = self.find(&child_path(at, key)) else { continue };
                push(out, line, index + 1, start);
                start = index + 1;
                self.walk(child, line, out);
            }
        }
        push(out, line, len, start);
    }

    /// The open groups of groups under a level, through those that
    /// have answered, that have not answered yet, as far as the rows
    /// wanted reach from `line`, where the level would start: those
    /// further down move only rows out of view. One whose first fetch
    /// failed is not waited for.
    fn unanswered(&self, level: usize, mut line: usize, out: &mut Vec<usize>) {
        let at = &self.levels[level];
        if at.path.len() + 1 >= self.depth {
            return;
        }
        for entry in at.rows.range(..at.len(self.block)).map(|(_, entry)| entry) {
            if line > self.horizon {
                return;
            }
            line = line.saturating_add(1);
            let Entry::Group { key, .. } = entry else { continue };
            let Some(child) = self.find(&child_path(at, key)) else { continue };
            let child_at = &self.levels[child];
            if child_at.answered {
                self.unanswered(child, line, out);
            } else if !child_at.failed.contains_key(&0) {
                out.push(child);
            }
        }
    }

    /// Every level under a level, through its loaded group rows.
    fn reach(&self, level: usize, out: &mut Vec<usize>) {
        let at = &self.levels[level];
        for entry in at.rows.values() {
            let Entry::Group { key, .. } = entry else { continue };
            if let Some(child) = self.find(&child_path(at, key)) {
                out.push(child);
                self.reach(child, out);
            }
        }
    }

    /// The level and index of a view row.
    fn locate(&self, line: usize) -> Option<(usize, usize)> {
        let after = self.segs.partition_point(|seg| seg.first <= line);
        let seg = self.segs.get(after.checked_sub(1)?)?;
        (line < seg.first.saturating_add(seg.len))
            .then(|| (seg.level, seg.start + (line - seg.first)))
    }

    fn line_of(&self, level: usize, index: usize) -> Option<usize> {
        let segs = self.by_level.get(level)?;
        let after = segs.partition_point(|seg| self.segs[*seg].start <= index);
        let seg = &self.segs[*segs.get(after.checked_sub(1)?)?];
        (index < seg.start.saturating_add(seg.len))
            .then(|| seg.first.saturating_add(index - seg.start))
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
        let path = child_path(level, key);
        let open = self.find(&path).is_some();
        let (depth, count, aggregates) = (level.path.len(), *count, aggregates.clone());
        Some(PagedGroup { depth, path, count, aggregates, open })
    }

    pub fn is_fresh(&self, line: usize) -> bool {
        self.entry(line)
            .is_some_and(|(level, index, _)| level.fresh.contains(&(index / self.block)))
    }

    pub fn position_of(&self, id: RowId) -> Option<usize> {
        let (level, index) = *self.ids.get(&id)?;
        self.line_of(level, index)
    }

    /// The view rows of every loaded data row, in order.
    pub fn data_positions(&self) -> Vec<usize> {
        let mut positions = Vec::new();
        for seg in &self.segs {
            let level = &self.levels[seg.level];
            let rows = level.rows.range(seg.start..seg.start.saturating_add(seg.len));
            let data = rows.filter(|(_, entry)| matches!(entry, Entry::Data(_)));
            positions.extend(data.map(|(index, _)| seg.first.saturating_add(index - seg.start)));
        }
        positions
    }

    pub fn cached_rows(&self) -> usize {
        self.levels.iter().map(|level| level.rows.len()).sum()
    }

    pub fn cached_bytes(&self) -> usize {
        self.levels.iter().flat_map(|level| level.rows.values()).map(entry_bytes).sum()
    }

    /// The blocks the view rows want, those shown first, then the
    /// margin, then levels not answered whose place is among them.
    pub fn want(&mut self, shown: Range<usize>, margin: Range<usize>) {
        let mut wanted: Vec<(usize, usize)> = Vec::new();
        if !self.answered() {
            wanted.push((0, 0));
        }
        for lines in [shown.clone(), margin.clone()] {
            let from =
                self.segs.partition_point(|seg| seg.first.saturating_add(seg.len) <= lines.start);
            for seg in self.segs[from..].iter().take_while(|seg| seg.first < lines.end) {
                let from = lines.start.max(seg.first);
                let to = lines.end.min(seg.first.saturating_add(seg.len));
                if from >= to {
                    continue;
                }
                let first = (seg.start + (from - seg.first)) / self.block;
                let last = (seg.start + (to - 1 - seg.first)) / self.block;
                wanted.extend((first..=last).map(|block| (seg.level, block)));
            }
            let from = self.pending.partition_point(|(_, line)| *line < lines.start);
            let pending = self.pending[from..].iter().take_while(|(_, line)| *line <= lines.end);
            wanted.extend(pending.map(|(level, _)| (*level, 0)));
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
    /// loses its rows and its groups' rows, a group no longer among
    /// its level's rows loses them too, and an open one gets a level
    /// to fetch.
    pub fn expand(&mut self, expansion: &Expansion) {
        let open = |path: &[Value]| (1..=path.len()).all(|end| expansion.is_open(&path[..end]));
        let before = self.levels.len();
        self.levels.retain(|level| level.path.is_empty() || open(&level.path));
        if self.levels.len() != before {
            self.reindex();
        }
        if std::mem::take(&mut self.regrouped) {
            self.prune();
        }
        // Levels moved: what was wanted is worked out again.
        self.wanted.clear();
        let (mut add, mut counts) = (Vec::new(), Vec::new());
        for level in &self.levels {
            if level.path.len() >= self.depth {
                continue;
            }
            for entry in level.rows.values() {
                let Entry::Group { key, count, .. } = entry else { continue };
                let path = child_path(level, key);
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
        for level in add {
            let at = self.levels.len();
            self.index.entry(path_hash(&level.path)).or_default().push(at);
            self.levels.push(level);
        }
        self.rebuild();
    }

    /// Drops the levels of groups no longer among their level's loaded
    /// rows, as when the source took a group's last row away, and the
    /// levels under them.
    fn prune(&mut self) {
        // Each level's group rows, by the hash of the key.
        let keys: Vec<HashMap<u64, Vec<usize>>> = (self.levels.iter())
            .map(|level| {
                let mut keys: HashMap<u64, Vec<usize>> = HashMap::new();
                for (index, entry) in &level.rows {
                    if let Entry::Group { key, .. } = entry {
                        keys.entry(path_hash(std::slice::from_ref(key))).or_default().push(*index);
                    }
                }
                keys
            })
            .collect();
        let mut order: Vec<usize> = (0..self.levels.len()).collect();
        order.sort_by_key(|at| self.levels[*at].path.len());
        let mut keep = vec![false; self.levels.len()];
        for at in order {
            let path = &self.levels[at].path;
            let Some((key, parent)) = path.split_last() else {
                keep[at] = true;
                continue;
            };
            let Some(parent) = self.find(parent).filter(|parent| keep[*parent]) else { continue };
            // Only a level whose rows are all in and current says a
            // group is gone: one not seen may be in a block to come.
            if !self.levels[parent].is_whole(self.block) {
                keep[at] = true;
                continue;
            }
            let rows = &self.levels[parent].rows;
            let named = keys[parent].get(&path_hash(std::slice::from_ref(key)));
            keep[at] = named.into_iter().flatten().any(|index| {
                matches!(rows.get(index), Some(Entry::Group { key: found, .. }) if found.same_key(key))
            });
        }
        if keep.iter().all(|kept| *kept) {
            return;
        }
        let mut kept = keep.into_iter();
        self.levels.retain(|_| kept.next().unwrap_or(true));
        self.reindex();
    }

    fn child(&self, path: Vec<Value>, count: usize) -> Level {
        // A group of data rows holds as many as its count says; a
        // group of groups is not known until it is asked.
        let known = (path.len() == self.depth).then_some(Count::Exact(count));
        Level::new(path, known)
    }

    /// Takes in a page of one level's block. Says whether the source
    /// gave no rows where its count says there are some.
    pub fn put(&mut self, at: usize, fetch: &GroupFetch, rows: Vec<Entry>, count: Count) -> bool {
        self.regrouped |= self.levels[at].path.len() < self.depth;
        let page =
            Put { block: fetch.block, offset: fetch.offset, asked: fetch.asked, size: self.block };
        let (placed, empty) = self.levels[at].put(page, rows, count);
        for (id, index) in placed {
            self.ids.insert(id, (at, index));
        }
        empty
    }

    /// Fetches every block again; the rows stay until they arrive.
    pub fn reload(&mut self) {
        for level in &mut self.levels {
            level.fresh.clear();
            level.failed.clear();
            level.unkeyed.clear();
            level.partial.clear();
            level.end = None;
        }
    }

    /// Drops data blocks not wanted while more rows or bytes are held
    /// than the budget allows. Group rows stay: the layout stands on
    /// them.
    pub fn evict(&mut self, max_rows: usize, max_bytes: usize) {
        // With nothing known to be wanted, nothing is known to spare.
        if self.wanted.is_empty()
            || (self.cached_rows() <= max_rows && self.cached_bytes() <= max_bytes)
        {
            return;
        }
        let size = self.block;
        let wanted: HashSet<(usize, usize)> = self.wanted.iter().copied().collect();
        for (at, level) in self.levels.iter_mut().enumerate() {
            if level.path.len() < self.depth {
                continue;
            }
            let blocks: HashSet<usize> = level.rows.keys().map(|index| index / size).collect();
            for block in blocks {
                if !wanted.contains(&(at, block)) {
                    level.drop_block(block, size);
                }
            }
        }
    }
}

/// What a layout walk gives.
#[derive(Default)]
struct Walk {
    segs: Vec<Seg>,
    pending: Vec<(usize, usize)>,
    laid: Vec<usize>,
    /// Every level the walk came to, laid out, held back or waiting.
    reached: Vec<usize>,
}
