// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fetching the rows of a query that groups nothing: blocks by
//! position, and the pages that fill them.

use grid_core::{
    Count, FetchRequest, Page, PageRequest, PageRow, RequestId, SourceError, SourceRequest, Value,
};

use std::ops::Range;

use super::{Fetching, PagedRow, PagedRows, Polled};

impl PagedRows {
    pub(super) fn request_flat(&mut self) {
        let size = self.config.block_rows;
        let rows = self.row_count();
        // Shown blocks first, then the margin after, then before.
        let mut order: Vec<usize> = Vec::new();
        if !self.answered || rows == 0 {
            order.push(0);
            self.wanted = [0..1, 0..0, 0..0];
        } else {
            let start = self.shown.start.min(rows - 1);
            let end = self.shown.end.clamp(start + 1, rows);
            let first = start / size;
            let last = (end - 1) / size;
            let low = start.saturating_sub(self.config.overscan_rows) / size;
            let high = (end.saturating_add(self.config.overscan_rows).min(rows) - 1) / size;
            order.extend(first..=last);
            order.extend(last + 1..=high);
            // Pinned rows come right after the rows shown.
            let top = 0..self.pins.0.min(rows).div_ceil(size);
            let bottom = (rows - self.pins.1.min(rows)) / size..(rows - 1) / size + 1;
            // Until the end is known, the last rows are not: the rows
            // laid out run one block past those loaded, and that block
            // moves with every page. Trailing pins stay placeholders.
            let ended = matches!(self.count, Count::Exact(_)) || self.end.is_some();
            let bottom = if self.pins.1 == 0 || !ended { 0..0 } else { bottom };
            let pinned: Vec<usize> = top.clone().chain(bottom.clone()).collect();
            order.splice(last + 1 - first..last + 1 - first, pinned);
            order.extend((low..first).rev());
            self.wanted = [low..high + 1, top, bottom];
        }
        let stray: Vec<RequestId> = self
            .fetches
            .iter()
            .filter(|(_, fetch)| !self.is_wanted(fetch.block))
            .map(|(id, _)| *id)
            .collect();
        for id in stray {
            self.fetches.remove(&id);
            self.source.cancel(id);
        }
        let shown = shown_blocks(self.answered && rows > 0, &self.shown, rows, size);
        for block in order {
            self.cache.touch(block);
            let stale = self.cache.is_stale(block);
            let have = if stale { 0 } else { self.cache.have(block) };
            let expected = if self.answered { self.expected(block) } else { size };
            if have >= expected
                || self.fetches.values().any(|fetch| fetch.block == block)
                || self.failed.get(&block).is_some_and(|retry| *retry > self.now)
            {
                continue;
            }
            if self.fetches.len() >= self.config.max_fetches {
                break;
            }
            let asked = expected - have;
            let (page, before) = self.flat_page(block, have, asked);
            let seek = !matches!(page, PageRequest::Range(_));
            if !seek && !shown.contains(&block) && self.wait_for_neighbour(block) {
                continue;
            }
            let id = self.id();
            let fetch = Fetching { block, offset: have, asked, before, seek, id: id.0 };
            self.fetches.insert(id, fetch);
            self.source.start(
                id,
                SourceRequest::Fetch(Box::new(FetchRequest::new(
                    self.query.clone(),
                    Vec::new(),
                    page,
                ))),
            );
        }
    }

    /// Whether a block of the margin waits for a block next to it
    /// that is being fetched, so that it can be asked next to its rows
    /// rather than by position. A neighbour not on its way, failed or
    /// short, is not waited for.
    fn wait_for_neighbour(&self, block: usize) -> bool {
        if !self.seeks() || self.unkeyed.contains(&block) {
            return false;
        }
        let next = [block.checked_sub(1), block.checked_add(1)];
        let coming = |at: usize| self.fetches.values().any(|fetch| fetch.block == at);
        next.into_iter().flatten().any(coming)
    }

    /// Whether blocks are asked next to loaded rows: the source
    /// prefers keys, and no edit that may move rows waits for its
    /// answer, since the rows loaded may no longer be where the
    /// source has them.
    fn seeks(&self) -> bool {
        self.source.capabilities().seek
            && !self.unsure
            && !self.sent.values().any(|sent| sent.moves(self.reorders()))
    }

    /// How to ask for a block's rows from `have` on: next to a loaded
    /// row when the source prefers keys and one is at hand, else by
    /// position. Says whether the page is asked before a row.
    fn flat_page(&self, block: usize, have: usize, asked: usize) -> (PageRequest, bool) {
        let size = self.config.block_rows;
        let start = block * size + have;
        let range = (PageRequest::Range(start..start + asked), false);
        if !self.seeks() || self.unkeyed.contains(&block) {
            return range;
        }
        let fresh = |block: usize| !self.cache.is_stale(block);
        let row = |position: usize| self.cache.row(position).map(|row| row.id);
        // The block's own last row, or the last of a whole block
        // just before it.
        let before_full = block > 0 && fresh(block - 1) && self.cache.have(block - 1) == size;
        if (have > 0 || before_full)
            && let Some(row) = row(start - 1)
        {
            return (PageRequest::After { row, limit: asked }, false);
        }
        // The first row of the next block, for a whole block.
        let next = block + 1;
        if have == 0
            && asked == size
            && fresh(next)
            && self.cache.have(next) > 0
            && let Some(row) = row(next * size)
        {
            return (PageRequest::Before { row, limit: asked }, true);
        }
        range
    }

    /// A page's count, and whether a short page may end the rows, set
    /// against the rows a find said are there. A page asked before
    /// cannot lay out fewer; one asked after says what holds now.
    fn against_known(
        &mut self,
        fetch: &Fetching,
        count: Count,
        cut: bool,
        reach: usize,
    ) -> (Count, bool) {
        let Some((floor, since)) = self.known else { return (count, true) };
        let older = fetch.id <= since;
        // A page cut short before the rows known would end them there.
        let short = cut && reach < floor;
        match count {
            Count::Exact(rows) if older && rows < floor => (Count::AtLeast(floor), false),
            // Asked before, it does not speak for the pages after it.
            Count::Exact(_) if older => (count, true),
            Count::Exact(_) => {
                self.known = None;
                (count, true)
            }
            _ if short && !older => {
                self.known = None;
                (count, true)
            }
            Count::AtLeast(rows) => (Count::AtLeast(rows.max(floor)), !short),
            Count::Unknown => (Count::AtLeast(floor), !short),
        }
    }

    fn fail(&mut self, block: usize, error: Option<SourceError>, polled: &mut Polled) {
        self.failed.insert(block, self.now.saturating_add(self.config.retry_delay(self.streak)));
        polled.errors.extend(error);
    }

    pub(super) fn page(
        &mut self,
        fetch: Fetching,
        page: Result<Page, SourceError>,
        polled: &mut Polled,
    ) {
        let page = match page {
            // The row it was asked next to has gone: ask by position.
            Err(SourceError::UnknownRow(_)) if fetch.seek => {
                self.unkeyed.insert(fetch.block);
                return;
            }
            Ok(page) if fetch.before && page.rows.len() != fetch.asked => {
                // Rows before a known one fill the block to its end;
                // fewer than asked leave where they start unknown.
                self.unkeyed.insert(fetch.block);
                return;
            }
            Ok(page) => page,
            Err(error) => return self.fail(fetch.block, Some(error), polled),
        };
        self.totals = page.totals;
        let width = self.source.schema().len();
        let mut rows = Vec::with_capacity(page.rows.len().min(fetch.asked));
        // A tree's rows say where they sit; one that does not is a root
        // with nothing under it.
        let is_tree = self.query.tree.is_some();
        let mut places = page.tree.into_iter();
        for row in page.rows.into_iter().take(fetch.asked) {
            let place = places.next();
            let PageRow::Data { id, mut values } = row else {
                let error = SourceError::Unsupported("group rows in a page of flat rows");
                return self.fail(fetch.block, Some(error), polled);
            };
            values.resize(width, Value::Null);
            let tree = is_tree.then(|| place.unwrap_or_default());
            rows.push(PagedRow { id, values, tree });
        }
        let start = fetch.block * self.config.block_rows + fetch.offset;
        self.answered = true;
        let cut = rows.len() < fetch.asked;
        let (count, ends) = self.against_known(&fetch, page.count, cut, start + rows.len());
        self.count = count;
        polled.loaded = true;
        match count {
            Count::Exact(total) => {
                self.end = None;
                rows.truncate(total.saturating_sub(start));
                self.cache.truncate(total);
                if rows.is_empty() && start < total {
                    // The source says there are rows here and gave
                    // none: ask again later, not on every frame.
                    return self.fail(fetch.block, None, polled);
                }
            }
            _ if rows.len() < fetch.asked && ends => {
                // Rows that came back move the end to where they stop.
                // An empty page only says nothing is from there on, so
                // an end found before it, by another page, stands.
                let end = match self.end {
                    Some(end) if rows.is_empty() => end.min(start),
                    _ => start + rows.len(),
                };
                self.end = Some(end);
                self.cache.truncate(end);
            }
            _ if self.end.is_some_and(|end| end < start + rows.len()) => self.end = None,
            _ => {}
        }
        self.failed.remove(&fetch.block);
        if self.cache.put(fetch.block, fetch.offset, rows) {
            self.overlay(fetch.block);
        }
        let wanted = self.wanted.clone();
        let keep = |block| wanted.iter().any(|blocks| blocks.contains(&block));
        self.cache.evict(self.config.max_rows, self.config.max_bytes, keep);
    }
}

/// The blocks of the rows shown.
fn shown_blocks(any: bool, shown: &Range<usize>, rows: usize, size: usize) -> Range<usize> {
    if !any {
        return 0..1;
    }
    let start = shown.start.min(rows - 1);
    let end = shown.end.clamp(start + 1, rows);
    start / size..(end - 1) / size + 1
}
