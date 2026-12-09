// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A window over rows that live elsewhere: the rows on screen and a
//! margin around them are fetched in blocks, kept up to a budget, and
//! everything else is a placeholder.

mod cache;
mod delayed;
mod edits;

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

use grid_core::{
    Capabilities, Change, ColumnSpec, Count, FetchRequest, Page, PageRequest, PageRow, PagedSource,
    RequestId, RowId, SourceError, SourceReply, SourceRequest, Value, ViewQuery,
};

use cache::Cache;
pub use cache::PagedRow;
pub use delayed::DelayedSource;
pub use edits::Settled;

/// How much a [`PagedRows`] fetches and keeps.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PagedConfig {
    /// Rows in one block, and at most in one fetch.
    pub block_rows: usize,
    /// Rows fetched ahead of and behind the rows shown.
    pub overscan_rows: usize,
    /// The most rows kept. The rows shown and their margin are always
    /// kept, even past this.
    pub max_rows: usize,
    /// The most bytes kept, by estimate, with the same exception.
    pub max_bytes: usize,
    /// The most fetches waiting for an answer at once.
    pub max_fetches: usize,
    /// How long after a failed fetch its rows are asked for again, in
    /// milliseconds of the host's clock.
    pub retry_ms: u64,
}

impl Default for PagedConfig {
    fn default() -> Self {
        Self {
            block_rows: 200,
            overscan_rows: 200,
            max_rows: 20_000,
            max_bytes: 64 << 20,
            max_fetches: 4,
            retry_ms: 2_000,
        }
    }
}

/// What a [`PagedRows::poll`] took in.
#[derive(Debug, Default, PartialEq)]
pub struct Polled {
    /// Rows arrived, or the count changed: draw again.
    pub loaded: bool,
    /// Batches of edits the source answered.
    pub settled: Vec<Settled>,
    /// Changes other parties made, as the source listed them.
    pub changes: Vec<Change>,
    /// Fetches that failed. Their rows stay placeholders and are
    /// asked for again later.
    pub errors: Vec<SourceError>,
}

impl Polled {
    /// Whether the poll took nothing in.
    pub fn is_empty(&self) -> bool {
        !self.loaded && self.settled.is_empty() && self.changes.is_empty() && self.errors.is_empty()
    }
}

struct Fetching {
    block: usize,
    /// The first row asked for, counted from the block's first.
    offset: usize,
    asked: usize,
}

/// The rows of one query against a [`PagedSource`], by position.
///
/// The view says which rows it shows ([`show`](Self::show)); the rows
/// and a margin are asked of the source in blocks. The host calls
/// [`poll`](Self::poll) when the source has answers. Between the two,
/// a row that is not loaded is `None`: a placeholder.
///
/// ```
/// use grid_core::*;
/// use grid_query::{MemorySource, PagedConfig, PagedRows};
///
/// let mut table = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
/// for n in 0..1_000 {
///     table.push(&[Value::Int(n)])?;
/// }
/// // Any source that answers at once stands in for one that does not.
/// let source = Immediate::new(MemorySource::new(table));
/// let mut rows = PagedRows::new(Box::new(source), PagedConfig::default());
///
/// // The view shows rows 0 to 30: asked for, and not there yet.
/// rows.show(0..30, 0);
/// assert!(rows.row(0).is_none());
/// // The host polls when the source has answered.
/// assert!(rows.poll(0).loaded);
/// assert_eq!(rows.count(), Count::Exact(1_000));
/// assert_eq!(rows.value(7, 0), Some(&Value::Int(7)));
/// // Rows far from the ones shown are placeholders.
/// assert!(rows.row(900).is_none());
///
/// // An edit shows at once and is settled by a later poll.
/// let row = rows.row_id(7).unwrap();
/// let edit = Edit::SetCell { row, column: ColumnId::new("n"), value: Value::Int(70) };
/// let (id, _) = rows.send(&[edit])?;
/// assert_eq!(rows.value(7, 0), Some(&Value::Int(70)));
/// let settled = rows.poll(0).settled;
/// assert!(settled[0].id == id && settled[0].outcome.is_ok());
/// # Ok::<(), SourceError>(())
/// ```
pub struct PagedRows {
    source: Box<dyn PagedSource>,
    config: PagedConfig,
    query: ViewQuery,
    cache: Cache,
    count: Count,
    /// Where the rows end, found by a page shorter than asked.
    end: Option<usize>,
    /// Whether the source has answered this query at all.
    answered: bool,
    /// The row count that stands until it has.
    carried: usize,
    shown: Range<usize>,
    /// Rows pinned at the top and at the bottom, drawn wherever the
    /// view is scrolled to.
    pins: (usize, usize),
    /// The blocks last wanted: shown or in the margin, then those of
    /// the pinned rows.
    wanted: [Range<usize>; 3],
    /// A cell with an edit waiting was changed by its answer or by
    /// someone else, and not shown: fetch again once no edit waits.
    unsure: bool,
    fetches: HashMap<RequestId, Fetching>,
    /// Blocks whose fetch failed, and when to ask again.
    failed: HashMap<usize, u64>,
    sent: BTreeMap<RequestId, edits::Sent>,
    /// Refused cells kept on screen until put back.
    held: edits::Held,
    next: u64,
    version: u64,
    now: u64,
}

impl PagedRows {
    /// A window over a source, with nothing loaded yet.
    pub fn new(source: Box<dyn PagedSource>, config: PagedConfig) -> Self {
        let config = PagedConfig {
            block_rows: config.block_rows.max(1),
            max_fetches: config.max_fetches.max(1),
            ..config
        };
        Self {
            source,
            config,
            query: ViewQuery::default(),
            cache: Cache::new(config.block_rows),
            count: Count::Unknown,
            end: None,
            answered: false,
            carried: 0,
            shown: 0..0,
            pins: (0, 0),
            wanted: [0..1, 0..0, 0..0],
            unsure: false,
            fetches: HashMap::new(),
            failed: HashMap::new(),
            sent: BTreeMap::new(),
            held: edits::Held::default(),
            next: 0,
            version: 0,
            now: 0,
        }
    }

    /// The source's columns, in order.
    pub fn schema(&self) -> &[ColumnSpec] {
        self.source.schema()
    }

    /// What the source does itself.
    pub fn capabilities(&self) -> Capabilities {
        self.source.capabilities()
    }

    /// The query the rows answer.
    pub fn query(&self) -> &ViewQuery {
        &self.query
    }

    /// Why the source cannot run a query, if it cannot.
    pub fn check(&self, query: &ViewQuery) -> Result<(), SourceError> {
        let can = self.source.capabilities();
        let refuse = |what| Err(SourceError::Unsupported(what));
        if query.filter.is_some() && !can.filter {
            return refuse("filters");
        }
        if !query.search.trim().is_empty() && !can.search {
            return refuse("search");
        }
        if !query.sort.is_empty() && !can.sort {
            return refuse("sorting");
        }
        if !query.group_by.is_empty() {
            return refuse("grouping on a paged source");
        }
        if !query.aggregates.is_empty() {
            return refuse("aggregates on a paged source");
        }
        Ok(())
    }

    /// Changes the query. The loaded rows go, and the row count stands
    /// until the first page of the new query arrives. A query the
    /// source cannot run is refused and nothing changes.
    pub fn set_query(&mut self, query: ViewQuery) -> Result<(), SourceError> {
        self.check(&query)?;
        if query == self.query {
            return Ok(());
        }
        self.carried = self.row_count();
        self.answered = false;
        self.query = query;
        self.cache.clear();
        self.count = Count::Unknown;
        self.end = None;
        self.drop_fetches();
        self.version += 1;
        Ok(())
    }

    /// How many rows to lay out, placeholders included. With an exact
    /// count, that many. Otherwise the rows known of and one more
    /// block, until a page comes back short and shows the end.
    pub fn row_count(&self) -> usize {
        if !self.answered {
            return self.carried;
        }
        let least = match (self.count, self.end) {
            (Count::Exact(rows), _) => return rows,
            (_, Some(end)) => return end,
            (Count::AtLeast(rows), None) => rows,
            (Count::Unknown, None) => 0,
        };
        least.max(self.cache.loaded_end()).saturating_add(self.config.block_rows)
    }

    /// What is known of the row count: exact once the source says so
    /// or the end was reached.
    pub fn count(&self) -> Count {
        match (self.answered, self.count, self.end) {
            (false, ..) => Count::Unknown,
            (_, Count::Exact(rows), _) | (_, _, Some(rows)) => Count::Exact(rows),
            (_, Count::AtLeast(rows), None) => Count::AtLeast(rows.max(self.cache.loaded_end())),
            (_, Count::Unknown, None) if self.cache.loaded_end() > 0 => {
                Count::AtLeast(self.cache.loaded_end())
            }
            _ => Count::Unknown,
        }
    }

    /// The row at a position, if it is loaded.
    pub fn row(&self, position: usize) -> Option<&PagedRow> {
        self.cache.row(position).filter(|_| position < self.row_count())
    }

    /// The ID of the row at a position, if it is loaded.
    pub fn row_id(&self, position: usize) -> Option<RowId> {
        self.row(position).map(|row| row.id)
    }

    /// A loaded cell's value, by position and the column's place in
    /// the schema.
    pub fn value(&self, position: usize, column: usize) -> Option<&Value> {
        self.row(position)?.values.get(column)
    }

    /// Where a row is, if it is loaded.
    pub fn position_of(&self, id: RowId) -> Option<usize> {
        self.cache.position_of(id)
    }

    /// Changes whenever what the rows show changes, so a view knows
    /// what it drew is out of date.
    pub fn version(&self) -> u64 {
        self.version
    }

    /// Whether the row at a position is loaded and its block is not
    /// waiting to be fetched again after [`reload`](Self::reload).
    pub fn is_fresh(&self, position: usize) -> bool {
        self.row(position).is_some() && !self.cache.is_stale(position / self.config.block_rows)
    }

    /// Whether a fetch is waiting for its answer.
    pub fn is_loading(&self) -> bool {
        !self.fetches.is_empty()
            || !self.answered
            || self.failed.keys().any(|block| self.is_wanted(*block))
    }

    fn is_wanted(&self, block: usize) -> bool {
        self.wanted.iter().any(|blocks| blocks.contains(&block))
    }

    /// Says how many rows are pinned at the top and at the bottom.
    /// They are fetched and kept like the rows shown. Rows pinned at
    /// the bottom are fetched once the count is exact or the end has
    /// been reached; until then they are placeholders.
    pub fn set_pins(&mut self, leading: usize, trailing: usize) {
        self.pins = (leading, trailing);
    }

    /// How many batches of edits the source has not answered.
    pub fn unsettled(&self) -> usize {
        self.sent.len()
    }

    /// How many rows are held.
    pub fn cached_rows(&self) -> usize {
        self.cache.rows()
    }

    /// Roughly how many bytes the held rows take.
    pub fn cached_bytes(&self) -> usize {
        self.cache.bytes()
    }

    /// Says which rows are on screen, at `now` on the host's clock in
    /// milliseconds, and asks the source for those not loaded, with
    /// the margin around them. Fetches for rows no longer wanted are
    /// cancelled. Returns at once.
    pub fn show(&mut self, rows: Range<usize>, now: u64) {
        self.now = self.now.max(now);
        self.shown = rows;
        self.request();
    }

    /// How many of a block's rows there are to load.
    fn expected(&self, block: usize) -> usize {
        let first = block.saturating_mul(self.config.block_rows);
        let end = match (self.count, self.end) {
            (Count::Exact(rows), _) | (_, Some(rows)) => rows,
            _ => usize::MAX,
        };
        end.saturating_sub(first).min(self.config.block_rows)
    }

    fn request(&mut self) {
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

    fn id(&mut self) -> RequestId {
        self.next += 1;
        RequestId(self.next)
    }

    fn drop_fetches(&mut self) {
        for (id, _) in self.fetches.drain() {
            self.source.cancel(id);
        }
        self.failed.clear();
    }

    /// The rows may have changed at the source. The rows on screen
    /// stay until they have been fetched again; the rest go.
    pub fn reload(&mut self) {
        self.drop_fetches();
        let wanted = self.wanted.clone();
        self.cache.stale(|block| wanted.iter().any(|blocks| blocks.contains(&block)));
        self.unsure = false;
        if self.cache.is_empty() || self.row_count() == 0 {
            self.carried = self.row_count();
            self.answered = false;
        }
        // The rows may go on past where they ended.
        self.end = None;
    }

    /// Takes in what the source has answered and what others changed,
    /// at `now` on the host's clock, and asks for what is still
    /// missing. The host calls this when the source has something.
    pub fn poll(&mut self, now: u64) -> Polled {
        self.now = self.now.max(now);
        let mut polled = Polled::default();
        let changes = self.source.changes();
        if !changes.is_empty() {
            self.changed_elsewhere(&changes);
            polled.changes = changes;
        }
        for (id, reply) in self.source.poll() {
            match reply {
                SourceReply::Page(page) => {
                    if let Some(fetch) = self.fetches.remove(&id) {
                        self.page(fetch, page, &mut polled);
                    }
                }
                SourceReply::Applied(outcome) => {
                    if let Some(sent) = self.sent.remove(&id) {
                        let settled = self.settle(id, sent, outcome);
                        polled.settled.push(settled);
                    }
                }
            }
        }
        if !polled.is_empty() {
            self.version += 1;
        }
        self.request();
        polled
    }

    fn fail(&mut self, block: usize, error: Option<SourceError>, polled: &mut Polled) {
        self.failed.insert(block, self.now.saturating_add(self.config.retry_ms));
        polled.errors.extend(error);
    }

    fn page(&mut self, fetch: Fetching, page: Result<Page, SourceError>, polled: &mut Polled) {
        let page = match page {
            Ok(page) => page,
            Err(error) => return self.fail(fetch.block, Some(error), polled),
        };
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
