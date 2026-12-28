// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fetching a grouped query's levels: the top level's groups, then
//! the rows of each open group by its path of keys.

use grid_core::{
    FetchRequest, Page, PageRequest, PageRow, RowId, SourceError, SourceRequest, Value,
};

use super::groups::{Entry, GroupFetch, Level, PagedGroup, Tree};
use super::{PagedRow, PagedRows, Polled};

impl PagedGroup {
    /// A closed group with no aggregates, at a depth, by its path of
    /// keys, holding `count` data rows.
    pub fn new(depth: usize, path: Vec<Value>, count: usize) -> Self {
        Self { depth, path, count, aggregates: Vec::new(), open: false }
    }
}

impl PagedRows {
    /// The group header at a view row, if the query groups and the
    /// row is a loaded group row.
    pub fn group(&self, position: usize) -> Option<PagedGroup> {
        self.groups.as_ref()?.group(position)
    }

    /// Whether the query groups its rows.
    pub fn is_grouped(&self) -> bool {
        self.groups.is_some()
    }

    /// The query's aggregates over every row of the view, as the
    /// source gave them with its last page of the top level; empty
    /// until then.
    pub fn totals(&self) -> &[Value] {
        match &self.groups {
            Some(tree) => &tree.totals,
            None => &self.totals,
        }
    }

    /// Starts over for a new query: a tree of levels when it groups.
    pub(super) fn regroup(&mut self) {
        let depth = self.query.group_by.len();
        self.groups = (depth > 0).then(|| Tree::new(depth, self.config.block_rows));
        self.totals.clear();
    }

    pub(super) fn request_grouped(&mut self) {
        let Some(tree) = &mut self.groups else { return };
        let size = self.config.block_rows;
        let lines = tree.lines();
        let (shown, margin) = if lines == 0 {
            (0..0, 0..0)
        } else {
            let start = self.shown.start.min(lines - 1);
            let end = self.shown.end.clamp(start + 1, lines);
            let low = start.saturating_sub(self.config.overscan_rows);
            let high = end.saturating_add(self.config.overscan_rows).min(lines);
            (start..end, low..high)
        };
        // How far down the view reaches, whatever is laid out yet: a
        // group of groups opening waits for the levels under it as far.
        tree.horizon = self.shown.end.saturating_add(self.config.overscan_rows);
        tree.want(shown, margin);
        let wanted: Vec<(Vec<Value>, usize)> = tree
            .wanted
            .iter()
            .map(|(level, block)| (tree.levels[*level].path.clone(), *block))
            .collect();
        let is_wanted = |fetch: &GroupFetch| {
            wanted
                .iter()
                .any(|(path, block)| *block == fetch.block && Value::same_path(path, &fetch.path))
        };
        let stray: Vec<_> =
            tree.fetches.iter().filter(|(_, fetch)| !is_wanted(fetch)).map(|(id, _)| *id).collect();
        for id in stray {
            tree.fetches.remove(&id);
            self.source.cancel(id);
        }
        let mut asks = Vec::new();
        let seek = self.source.capabilities().seek;
        for (place, (level, block)) in tree.wanted.clone().into_iter().enumerate() {
            let at = &tree.levels[level];
            let waiting = tree
                .fetches
                .values()
                .any(|fetch| fetch.block == block && Value::same_path(&fetch.path, &at.path));
            let offset = at.partial.get(&block).copied().unwrap_or(0);
            let asked = at.expected(block, size).saturating_sub(offset);
            if at.fresh.contains(&block)
                || asked == 0
                || waiting
                || at.failed.get(&block).is_some_and(|retry| *retry > self.now)
            {
                continue;
            }
            if tree.fetches.len() + asks.len() >= self.config.max_fetches {
                break;
            }
            let seek = seek && at.path.len() == tree.depth && !at.unkeyed.contains(&block);
            let page = match offset {
                0 => level_page(at, block, size, asked, seek),
                _ => {
                    let from = block.saturating_mul(size).saturating_add(offset);
                    PageRequest::Range(from..from.saturating_add(asked))
                }
            };
            let by_place = matches!(page, PageRequest::Range(_));
            let coming = |near: usize| {
                let on_way = |fetch: &GroupFetch| {
                    fetch.block == near && Value::same_path(&fetch.path, &at.path)
                };
                tree.fetches.values().any(on_way) || asks.iter().any(on_way)
            };
            let next = [block.checked_sub(1), block.checked_add(1)];
            let waits = next.into_iter().flatten().any(coming);
            if seek && by_place && place >= tree.shown && waits {
                continue;
            }
            asks.push(GroupFetch { path: at.path.clone(), block, offset, asked, page });
        }
        for fetch in asks {
            self.next += 1;
            let id = grid_core::RequestId(self.next);
            let request =
                FetchRequest::new(self.query.clone(), fetch.path.clone(), fetch.page.clone());
            if let Some(tree) = &mut self.groups {
                tree.fetches.insert(id, fetch);
            }
            self.source.start(id, SourceRequest::Fetch(Box::new(request)));
        }
    }

    /// Takes in a page for a grouped query's fetch. Returns false
    /// when the fetch is not one of the tree's.
    pub(super) fn page_grouped(
        &mut self,
        id: grid_core::RequestId,
        page: &mut Option<Result<Page, SourceError>>,
        polled: &mut Polled,
    ) -> bool {
        let Some(tree) = &mut self.groups else { return false };
        let Some(fetch) = tree.fetches.remove(&id) else { return false };
        let Some(level) = tree.find(&fetch.path) else { return true };
        let retry = self.now.saturating_add(self.config.retry_delay(self.streak));
        let mut fail = |tree: &mut Tree, error: SourceError| {
            tree.levels[level].failed.insert(fetch.block, retry);
            polled.errors.push(error);
        };
        let seek = !matches!(fetch.page, PageRequest::Range(_));
        let before = matches!(fetch.page, PageRequest::Before { .. });
        let page = match page.take() {
            // The row it was asked next to has gone, or rows before
            // one fell short of the block: ask by position.
            Some(Err(SourceError::UnknownRow(_))) if seek => {
                tree.levels[level].unkeyed.insert(fetch.block);
                return true;
            }
            Some(Ok(page)) if before && page.rows.len() != fetch.asked => {
                tree.levels[level].unkeyed.insert(fetch.block);
                return true;
            }
            Some(Ok(page)) => page,
            Some(Err(error)) => {
                fail(tree, error);
                return true;
            }
            None => return true,
        };
        let width = self.source.schema().len();
        let groups = fetch.path.len() < tree.depth;
        let mut rows = Vec::with_capacity(page.rows.len().min(fetch.asked));
        for row in page.rows.into_iter().take(fetch.asked) {
            match row {
                PageRow::Group { key, count, aggregates } if groups => {
                    rows.push(Entry::Group { key, count, aggregates });
                }
                PageRow::Data { id, mut values } if !groups => {
                    values.resize(width, Value::Null);
                    rows.push(Entry::Data(PagedRow { id, values, tree: None }));
                }
                _ => {
                    let why = "rows of another kind than the level holds";
                    fail(tree, SourceError::Unsupported(why));
                    return true;
                }
            }
        }
        if fetch.path.is_empty() {
            tree.totals = page.totals;
        }
        if tree.put(level, &fetch, rows, page.count) {
            // Rows said to be there and none given: ask again later,
            // not on every poll.
            tree.levels[level].failed.insert(fetch.block, retry);
        }
        self.overlay_grouped(&fetch.path, fetch.block);
        polled.loaded = true;
        true
    }
}

/// How to ask for a whole block of a level: after the last row of a
/// full block before it, or before the first row of the next, when
/// `seek` and such a row is loaded; else by position.
fn level_page(at: &Level, block: usize, size: usize, asked: usize, seek: bool) -> PageRequest {
    let start = block.saturating_mul(size);
    if seek {
        let full = |block: usize| at.fresh_rows(block, size) == size;
        if block > 0
            && full(block - 1)
            && let Some(row) = at.data_id(start - 1)
        {
            return PageRequest::After { row, limit: asked };
        }
        let next = block + 1;
        if asked == size
            && at.fresh_rows(next, size) > 0
            && let Some(row) = at.data_id(start + size)
        {
            return PageRequest::Before { row, limit: asked };
        }
    }
    PageRequest::Range(start..start + asked)
}

impl Tree {
    /// Where a loaded data row is: its level and its place there.
    fn place_of(&self, id: RowId) -> Option<(usize, usize)> {
        let (level, index) = *self.ids.get(&id)?;
        match self.levels.get(level)?.rows.get(&index)? {
            Entry::Data(row) if row.id == id => Some((level, index)),
            _ => None,
        }
    }

    /// A loaded data row, by ID.
    pub(super) fn data(&self, id: RowId) -> Option<&PagedRow> {
        let (level, index) = self.place_of(id)?;
        match self.levels[level].rows.get(&index)? {
            Entry::Data(row) => Some(row),
            Entry::Group { .. } => None,
        }
    }

    /// Sets a loaded cell and gives back what it held.
    pub(super) fn set(&mut self, id: RowId, column: usize, value: Value) -> Option<Value> {
        let (level, index) = self.place_of(id)?;
        let Some(Entry::Data(row)) = self.levels[level].rows.get_mut(&index) else { return None };
        Some(std::mem::replace(row.values.get_mut(column)?, value))
    }

    /// Whether a loaded data row is in a level's block.
    pub(super) fn is_in(&self, id: RowId, path: &[Value], block: usize) -> bool {
        self.place_of(id).is_some_and(|(level, index)| {
            index / self.block == block && Value::same_path(&self.levels[level].path, path)
        })
    }
}
