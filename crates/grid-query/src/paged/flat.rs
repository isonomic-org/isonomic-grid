// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Fetching the rows of a query that groups nothing: blocks by
//! position, and the pages that fill them.

use grid_core::{
    Count, FetchRequest, Page, PageRequest, PageRow, RequestId, SourceError, SourceRequest, Value,
};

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
            let start = block * size + have;
            let asked = expected - have;
            let id = self.id();
            self.fetches.insert(id, Fetching { block, offset: have, asked });
            self.source.start(
                id,
                SourceRequest::Fetch(Box::new(FetchRequest {
                    query: self.query.clone(),
                    group_path: Vec::new(),
                    page: PageRequest::Range(start..start + asked),
                })),
            );
        }
    }

    fn fail(&mut self, block: usize, error: Option<SourceError>, polled: &mut Polled) {
        self.failed.insert(block, self.now.saturating_add(self.config.retry_ms));
        polled.errors.extend(error);
    }

    pub(super) fn page(
        &mut self,
        fetch: Fetching,
        page: Result<Page, SourceError>,
        polled: &mut Polled,
    ) {
        let page = match page {
            Ok(page) => page,
            Err(error) => return self.fail(fetch.block, Some(error), polled),
        };
        self.totals = page.totals;
        let width = self.source.schema().len();
        let mut rows = Vec::with_capacity(page.rows.len().min(fetch.asked));
        for row in page.rows.into_iter().take(fetch.asked) {
            let PageRow::Data { id, mut values } = row else {
                let error = SourceError::Unsupported("group rows in a page of flat rows");
                return self.fail(fetch.block, Some(error), polled);
            };
            values.resize(width, Value::Null);
            rows.push(PagedRow { id, values });
        }
        let start = fetch.block * self.config.block_rows + fetch.offset;
        self.answered = true;
        self.count = page.count;
        polled.loaded = true;
        match page.count {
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
            _ if rows.len() < fetch.asked => {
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
