// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fetching a grouped query's levels: the top level's groups, then
//! the rows of each open group by its path of keys.

use grid_core::{FetchRequest, Page, PageRequest, PageRow, SourceError, SourceRequest, Value};

use super::groups::{Entry, GroupFetch, PagedGroup, Tree};
use super::{PagedRow, PagedRows, Polled};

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
        for (level, block) in tree.wanted.clone() {
            let at = &tree.levels[level];
            let waiting = tree
                .fetches
                .values()
                .any(|fetch| fetch.block == block && Value::same_path(&fetch.path, &at.path));
            let asked = at.expected(block, size);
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
            asks.push(GroupFetch { path: at.path.clone(), block, asked });
        }
        for fetch in asks {
            self.next += 1;
            let id = grid_core::RequestId(self.next);
            let start = fetch.block * size;
            let request = FetchRequest {
                query: self.query.clone(),
                group_path: fetch.path.clone(),
                page: PageRequest::Range(start..start + fetch.asked),
            };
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
        let retry = self.now.saturating_add(self.config.retry_ms);
        let mut fail = |tree: &mut Tree, error: SourceError| {
            tree.levels[level].failed.insert(fetch.block, retry);
            polled.errors.push(error);
        };
        let page = match page.take() {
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
                    rows.push(Entry::Data(PagedRow { id, values }));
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
        tree.put(level, &fetch, rows, page.count);
        tree.expand(&self.query.expanded);
        tree.evict(self.config.max_rows);
        tree.rebuild();
        polled.loaded = true;
        true
    }
}
