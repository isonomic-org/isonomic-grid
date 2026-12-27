// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A window over rows that live elsewhere: the rows on screen and a
//! margin around them are fetched in blocks, kept up to a budget, and
//! everything else is a placeholder.

mod asks;
mod cache;
mod config;
mod delayed;
mod edits;
mod flat;
mod grouped;
mod groups;
mod level;

use std::collections::{BTreeMap, HashMap, HashSet};
use std::ops::Range;

use grid_core::{
    Capabilities, Change, ColumnSpec, Count, PagedSource, RequestId, RowId, SourceError,
    SourceReply, Value, ViewQuery,
};

pub use asks::Answer;
use cache::Cache;
pub use cache::PagedRow;
pub use config::{MAX_RETRY_MS, PagedConfig};
pub use delayed::DelayedSource;
pub use edits::Settled;
pub use groups::PagedGroup;

/// What a [`PagedRows::poll`] took in.
#[derive(Debug, Default, PartialEq)]
#[non_exhaustive]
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
    /// Answers to facets, finds and gathers asked for.
    pub answers: Vec<(RequestId, Answer)>,
}

impl Polled {
    /// Whether the poll took nothing in.
    pub fn is_empty(&self) -> bool {
        let quiet = self.settled.is_empty() && self.changes.is_empty() && self.errors.is_empty();
        !self.loaded && quiet && self.answers.is_empty()
    }
}

struct Fetching {
    block: usize,
    /// The first row asked for, counted from the block's first.
    offset: usize,
    asked: usize,
    /// Asked before a known row, not by position or after one.
    before: bool,
    /// Asked next to a known row.
    seek: bool,
    /// The request's number, to tell fetches asked before rows were
    /// known from those asked after.
    id: u64,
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
    /// Polls in a row that failed a fetch and loaded nothing.
    streak: u32,
    /// Blocks whose last fetch by key did not fit, as when the row
    /// it was asked next to has gone: they are asked by position.
    unkeyed: HashSet<usize>,
    /// Rows known to be there, as a find's match past those laid out
    /// said, and the last request asked before: a page asked before
    /// cannot lay out fewer.
    known: Option<(usize, u64)>,
    sent: BTreeMap<RequestId, edits::Sent>,
    /// Refused cells kept on screen until put back.
    held: edits::Held,
    asks: asks::Asks,
    /// The levels of a grouped query; `None` when it groups nothing.
    groups: Option<groups::Tree>,
    /// The view's totals, from the last page of a flat query.
    totals: Vec<Value>,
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
            streak: 0,
            unkeyed: HashSet::new(),
            known: None,
            sent: BTreeMap::new(),
            held: edits::Held::default(),
            asks: asks::Asks::default(),
            groups: None,
            totals: Vec::new(),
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
        // A tree needs every row's parent: the source lays it out.
        if query.tree.is_some() && !can.tree {
            return refuse("tree data");
        }
        // A pivot is asked whole (`ask_pivot`), not as rows.
        if query.pivot.is_some() {
            return refuse("a pivot as rows");
        }
        if query.filter.is_some() && !can.filter {
            return refuse("filters");
        }
        if !query.search.trim().is_empty() && !can.search {
            return refuse("search");
        }
        if !query.search.trim().is_empty()
            && !query.search_options.is_default()
            && !can.search_options
        {
            return refuse("search options");
        }
        if !query.sort.is_empty() && !can.sort {
            return refuse("sorting");
        }
        if !query.group_by.is_empty() && !can.group {
            return refuse("grouping");
        }
        if !query.aggregates.is_empty() && !can.aggregate {
            return refuse("aggregates");
        }
        // A named function goes to the source only if it runs it.
        let mut names = Vec::new();
        if let Some(filter) = &query.filter {
            grid_core::function_names(filter, &mut names);
        }
        names.extend(query.aggregates.iter().filter_map(|aggregate| match aggregate.function {
            grid_core::AggregateFn::Named(name) => Some(name.as_str()),
            _ => None,
        }));
        if let Some(name) = names.into_iter().find(|name| !self.source.pushes_down(name)) {
            return Err(SourceError::UnknownFunction(name.to_owned()));
        }
        Ok(())
    }

    /// Changes the query. The loaded rows go, and the row count stands
    /// until the first page of the new query arrives. A query the
    /// source cannot run is refused and nothing changes.
    pub fn set_query(&mut self, query: ViewQuery) -> Result<(), SourceError> {
        self.check(&query)?;
        if query.same_as(&self.query) {
            return Ok(());
        }
        let same = ViewQuery { expanded: self.query.expanded.clone(), ..query.clone() };
        if let Some(tree) = self.groups.as_mut().filter(|_| same.same_as(&self.query)) {
            // Only groups opened or closed: the rows loaded stay.
            tree.expand(&query.expanded);
            self.query = query;
            self.version += 1;
            return Ok(());
        }
        self.carried = self.row_count();
        self.answered = false;
        self.query = query;
        self.cache.clear();
        self.count = Count::Unknown;
        self.end = None;
        self.known = None;
        self.drop_fetches();
        self.drop_gathers();
        self.regroup();
        self.version += 1;
        Ok(())
    }

    /// How many rows to lay out, placeholders included. With an exact
    /// count, that many. Otherwise the rows known of and one more
    /// block, until a page comes back short and shows the end.
    pub fn row_count(&self) -> usize {
        match &self.groups {
            Some(tree) if tree.answered() => return tree.lines(),
            _ if !self.answered => return self.carried,
            _ => {}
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
        if let Some(tree) = &self.groups {
            return tree.count();
        }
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

    /// Notes that the rows run to `rows` at least, as a find's match
    /// past those known says, so they are laid out and fetched. Says
    /// whether it was taken: not over a count the source gave exactly,
    /// a grouped view, or before the first answer.
    pub fn know_rows(&mut self, rows: usize) -> bool {
        if self.groups.is_some() || !self.answered || matches!(self.count, Count::Exact(_)) {
            return false;
        }
        if self.end.is_some_and(|end| end < rows) {
            self.end = None;
        }
        let least = match self.count {
            Count::AtLeast(known) => known.max(rows),
            _ => rows,
        };
        self.count = Count::AtLeast(least);
        // Pages asked from now on may say otherwise; those asked before
        // may not.
        let floor = self.known.map_or(least, |(known, _)| known.max(least));
        self.known = Some((floor, self.next));
        self.version += 1;
        true
    }

    /// The row at a position, if it is loaded.
    pub fn row(&self, position: usize) -> Option<&PagedRow> {
        if let Some(tree) = &self.groups {
            return tree.row(position);
        }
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
        if let Some(tree) = &self.groups {
            return tree.position_of(id);
        }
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
        if let Some(tree) = &self.groups {
            return tree.is_fresh(position);
        }
        self.row(position).is_some() && !self.cache.is_stale(position / self.config.block_rows)
    }

    /// Whether a fetch is waiting for its answer.
    pub fn is_loading(&self) -> bool {
        if let Some(tree) = &self.groups {
            return tree.is_loading();
        }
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
        self.groups.as_ref().map_or_else(|| self.cache.rows(), groups::Tree::cached_rows)
    }

    /// Roughly how many bytes the held rows take.
    pub fn cached_bytes(&self) -> usize {
        self.groups.as_ref().map_or_else(|| self.cache.bytes(), groups::Tree::cached_bytes)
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
        if self.groups.is_some() {
            self.request_grouped();
        } else {
            self.request_flat();
        }
    }

    fn id(&mut self) -> RequestId {
        self.next += 1;
        RequestId(self.next)
    }

    fn drop_fetches(&mut self) {
        let grouped = self.groups.iter_mut().flat_map(|tree| tree.fetches.drain());
        for id in self.fetches.drain().map(|(id, _)| id).chain(grouped.map(|(id, _)| id)) {
            self.source.cancel(id);
        }
        self.failed.clear();
        self.unkeyed.clear();
        self.streak = 0;
    }

    /// Asks again at once for the wanted rows whose fetch failed,
    /// rather than after the retry delay, as when a person retries.
    /// The rows already held stay.
    pub fn retry_now(&mut self) {
        self.failed.clear();
        if let Some(tree) = &mut self.groups {
            tree.levels.iter_mut().for_each(|level| level.failed.clear());
        }
        self.request();
    }

    /// The rows may have changed at the source. The rows on screen
    /// stay until they have been fetched again; the rest go.
    pub fn reload(&mut self) {
        self.drop_fetches();
        self.drop_gathers();
        if let Some(tree) = &mut self.groups {
            // Every level comes again: no cell is left in doubt.
            self.unsure = false;
            return tree.reload();
        }
        let wanted = self.wanted.clone();
        self.cache.stale(|block| wanted.iter().any(|blocks| blocks.contains(&block)));
        self.unsure = false;
        if self.cache.is_empty() || self.row_count() == 0 {
            self.carried = self.row_count();
            self.answered = false;
        }
        // The rows may go on past where they ended, or stop before rows
        // a find found.
        self.end = None;
        self.known = None;
    }

    /// Takes in what the source has answered and what others changed,
    /// at `now` on the host's clock, and asks for what is still
    /// missing. The host calls this when the source has something.
    pub fn poll(&mut self, now: u64) -> Polled {
        self.now = self.now.max(now);
        let mut polled = Polled::default();
        let changes = self.source.changes();
        if !changes.is_empty() && self.groups.is_some() {
            // Cells with no edit waiting take the new values at once;
            // rows and figures come again.
            self.take(&changes);
            self.reload();
            polled.changes = changes;
        } else if !changes.is_empty() {
            self.changed_elsewhere(&changes);
            polled.changes = changes;
        }
        for (id, reply) in self.source.poll() {
            match self.reshape(id, reply) {
                SourceReply::Page(page) => {
                    let mut page = Some(page);
                    if self.page_grouped(id, &mut page, &mut polled) {
                        continue;
                    }
                    let page = page.unwrap_or(Err(SourceError::Unsupported("a page")));
                    match self.fetches.remove(&id) {
                        Some(fetch) => self.page(fetch, page, &mut polled),
                        None => self.answer(id, SourceReply::Page(page), &mut polled),
                    }
                }
                SourceReply::Applied(outcome) => {
                    if let Some(sent) = self.sent.remove(&id) {
                        let settled = self.settle(id, sent, outcome);
                        polled.settled.push(settled);
                    }
                }
                other => self.answer(id, other, &mut polled),
            }
        }
        polled.answers.append(&mut self.asks.ready);
        let relaid = polled.loaded || !polled.errors.is_empty();
        self.streak = if polled.loaded {
            0
        } else {
            self.streak.saturating_add(u32::from(!polled.errors.is_empty()))
        };
        if let Some(tree) = self.groups.as_mut().filter(|_| relaid) {
            // Once for every page that came: laying the levels out
            // takes a walk through all of them.
            tree.evict(self.config.max_rows, self.config.max_bytes);
            tree.expand(&self.query.expanded);
        }
        if !polled.is_empty() {
            self.version += 1;
        }
        self.request();
        polled
    }
}
