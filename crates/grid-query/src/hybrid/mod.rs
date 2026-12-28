// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A source that runs part of a query, completed by the engine: the
//! source runs the stages it declares, and when the query needs one it
//! does not run, the engine loads the rows the source's part leaves,
//! all of them, and runs the rest over them as the in-memory source
//! does, under the same semantics. A stage is never run over part of
//! the rows: until they are all in, the request waits, and above a
//! limit it is refused with a reason.

mod split;

use std::collections::VecDeque;

use grid_core::{
    Capabilities, Change, ColumnSpec, Count, DataSource, Edit, FetchRequest, PageRequest, PageRow,
    PagedSource, RequestId, SourceError, SourceReply, SourceRequest, Table, ViewQuery,
};

pub use split::{EngineStage, SortFidelity, Split, split};

use crate::MemorySource;

/// How a [`HybridSource`] loads rows for the engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct HybridConfig {
    /// The most rows the engine loads to run a stage. A query whose
    /// source part leaves more is refused, so that a source that runs
    /// nothing is not read whole without bound.
    pub max_rows: usize,
    /// How many rows each request for the engine's rows asks.
    pub block: usize,
    /// How far the source's own sort follows the shared semantics.
    pub sort: SortFidelity,
}

impl Default for HybridConfig {
    fn default() -> Self {
        Self { max_rows: 100_000, block: 2_000, sort: SortFidelity::default() }
    }
}

impl HybridConfig {
    /// The most rows loaded for the engine.
    pub fn with_max_rows(mut self, max_rows: usize) -> Self {
        self.max_rows = max_rows;
        self
    }

    /// The rows asked in each request.
    pub fn with_block(mut self, block: usize) -> Self {
        self.block = block.max(1);
        self
    }

    /// How far the source's sort follows the shared semantics.
    pub fn with_sort(mut self, sort: SortFidelity) -> Self {
        self.sort = sort;
        self
    }
}

/// Ids of the requests for the engine's rows, counted down from the top
/// so they never meet the grid's.
const LOAD_IDS: u64 = u64::MAX;

/// The source's rows for one source part, loading or loaded.
struct Loaded {
    source: ViewQuery,
    table: Table,
    /// Where the next block starts in the source's rows.
    next: usize,
    /// The request under way for the next block, if still loading.
    asking: Option<RequestId>,
    /// The engine over the rows, once they are all in.
    done: Option<MemorySource>,
}

/// A [`PagedSource`] that runs every stage of a query: those its source
/// declares, by the source; the rest by the engine over the source's
/// rows, loaded whole. Edits, and lookups the source answers, go to
/// the source.
pub struct HybridSource<S> {
    inner: S,
    config: HybridConfig,
    copy: Option<Loaded>,
    /// Requests that wait for the engine's rows.
    waiting: Vec<(RequestId, SourceRequest)>,
    answers: VecDeque<(RequestId, SourceReply)>,
    /// Edits sent to the source, by request, to keep the copy in step.
    sent: Vec<(RequestId, Vec<Edit>)>,
    next_load: u64,
    last: Option<(ViewQuery, Capabilities, Split)>,
}

impl<S: PagedSource> HybridSource<S> {
    /// A source over `inner`, loading for the engine as `config` says.
    pub fn new(inner: S, config: HybridConfig) -> Self {
        Self {
            inner,
            config,
            copy: None,
            waiting: Vec::new(),
            answers: VecDeque::new(),
            sent: Vec::new(),
            next_load: LOAD_IDS,
            last: None,
        }
    }

    /// The source underneath.
    pub fn inner(&self) -> &S {
        &self.inner
    }

    /// The source underneath, to change it as another party would.
    pub fn inner_mut(&mut self) -> &mut S {
        &mut self.inner
    }

    /// How `query` is split now: decided once per query, and again when
    /// the source's capabilities change.
    pub fn split(&mut self, query: &ViewQuery) -> Split {
        let can = self.inner.capabilities();
        if let Some((last, at, split)) = &self.last
            && *at == can
            && last.same_as(query)
        {
            return split.clone();
        }
        let inner = &self.inner;
        let split = split::split(query, can, inner.schema(), self.config.sort, |name| {
            inner.pushes_down(name)
        });
        self.last = Some((query.clone(), can, split.clone()));
        split
    }

    /// The last split, in words, for a debug readout.
    pub fn readout(&self) -> Option<String> {
        self.last.as_ref().map(|(_, _, split)| split.readout())
    }

    /// How many of the engine's rows are loaded, and whether all are.
    pub fn loaded(&self) -> Option<(usize, bool)> {
        self.copy.as_ref().map(|copy| match &copy.done {
            Some(done) => (done.table().len(), true),
            None => (copy.table.len(), false),
        })
    }

    /// The query a request runs, when it runs one.
    fn query_of(request: &SourceRequest) -> Option<&ViewQuery> {
        match request {
            SourceRequest::Fetch(fetch) => Some(&fetch.query),
            SourceRequest::Facet(facet) => Some(&facet.query),
            SourceRequest::Find(find) => Some(&find.query),
            SourceRequest::Pivot(query) => Some(query),
            _ => None,
        }
    }

    /// Whether the source answers the request itself.
    fn passes(&mut self, request: &SourceRequest) -> bool {
        let can = self.inner.capabilities();
        let Some(query) = Self::query_of(request) else { return true };
        let lookup = match request {
            SourceRequest::Facet(_) => can.facet,
            SourceRequest::Find(_) => can.find,
            SourceRequest::Pivot(_) => can.pivot,
            _ => true,
        };
        lookup && self.split(query).is_source_only()
    }

    /// Starts loading the rows of a source part, unless they are
    /// loading or loaded.
    fn load(&mut self, source: &ViewQuery) {
        if self.copy.as_ref().is_some_and(|copy| copy.source.same_as(source)) {
            return;
        }
        if let Some(asking) = self.copy.take().and_then(|copy| copy.asking) {
            self.inner.cancel(asking);
        }
        let table = Table::new(self.inner.schema().to_vec());
        self.copy =
            Some(Loaded { source: source.clone(), table, next: 0, asking: None, done: None });
        self.ask_block();
    }

    fn ask_block(&mut self) {
        let Some(copy) = &mut self.copy else { return };
        let id = RequestId(self.next_load);
        self.next_load = self.next_load.wrapping_sub(1);
        let start = copy.next;
        copy.next = start.saturating_add(self.config.block);
        let page = PageRequest::Range(start..copy.next);
        copy.asking = Some(id);
        let request = FetchRequest::new(copy.source.clone(), Vec::new(), page);
        self.inner.start(id, SourceRequest::Fetch(Box::new(request)));
    }

    /// A block of the engine's rows arrived.
    fn took_block(&mut self, reply: SourceReply) {
        let page = match reply {
            SourceReply::Page(page) => page,
            _ => Err(SourceError::Unsupported("a reply of another kind")),
        };
        let Some(copy) = &mut self.copy else { return };
        copy.asking = None;
        let page = match page {
            Ok(page) => page,
            Err(error) => {
                self.copy = None;
                return self.fail_waiting(&error);
            }
        };
        let got = page.rows.len();
        for row in page.rows {
            if let PageRow::Data { id, values } = row {
                drop(copy.table.restore(id, &values));
            }
        }
        let have = copy.table.len();
        if have > self.config.max_rows
            || copy.next > self.config.max_rows.saturating_add(self.config.block)
        {
            self.copy = None;
            let error = SourceError::Limit("more rows than are loaded to sort, filter or group");
            return self.fail_waiting(&error);
        }
        let all = match page.count {
            Count::Exact(count) => copy.next >= count || got < self.config.block,
            _ => got < self.config.block,
        };
        if !all {
            return self.ask_block();
        }
        let table = std::mem::replace(&mut copy.table, Table::new(Vec::new()));
        copy.done = Some(MemorySource::new(table));
        self.answer_waiting();
    }

    fn fail_waiting(&mut self, error: &SourceError) {
        for (id, request) in std::mem::take(&mut self.waiting) {
            self.answers.push_back((id, failed(&request, error.clone())));
        }
    }

    /// Answers what waits for the engine's rows, those of the part
    /// loaded; the rest ask again.
    fn answer_waiting(&mut self) {
        for (id, request) in std::mem::take(&mut self.waiting) {
            self.start(id, request);
        }
    }

    /// Answers a request from the loaded rows, if they are the ones it
    /// needs and are all in.
    fn answer_here(&mut self, split: &Split, request: &SourceRequest) -> Option<SourceReply> {
        let copy = self.copy.as_mut()?;
        if !copy.source.same_as(&split.source) {
            return None;
        }
        let engine = copy.done.as_mut()?;
        let query = split.engine_query.clone();
        Some(match request {
            SourceRequest::Fetch(fetch) => {
                let fetch = FetchRequest::new(query, fetch.group_path.clone(), fetch.page.clone());
                SourceReply::Page(engine.fetch(&fetch))
            }
            SourceRequest::Facet(facet) => {
                let mut facet = (**facet).clone();
                facet.query = query;
                SourceReply::Facet(engine.facet(&facet))
            }
            SourceRequest::Find(find) => {
                let mut find = (**find).clone();
                find.query = query;
                SourceReply::Found(engine.find(&find))
            }
            SourceRequest::Pivot(_) => SourceReply::Pivot(engine.pivot(&query)),
            _ => return None,
        })
    }

    /// Keeps the loaded rows in step with changes to the source: a cell
    /// is set in place; any other change drops them, to load again.
    fn follow(&mut self, changes: &[Change]) {
        let mut edits = Vec::new();
        for change in changes {
            match change {
                Change::Cell { row, column, new, .. } => edits.push(Edit::SetCell {
                    row: *row,
                    column: column.clone(),
                    value: new.clone(),
                }),
                _ => return self.drop_copy(),
            }
        }
        // A filter or search the source ran may now keep other rows.
        let kept = self.copy.as_mut().and_then(|copy| {
            let all = copy.source.filter.is_none() && copy.source.search.trim().is_empty();
            copy.done.as_mut().filter(|_| all)
        });
        let applied = kept.is_some_and(|engine| {
            let applied = engine.apply(&edits).is_ok();
            drop(engine.changes());
            applied
        });
        if !applied {
            self.drop_copy();
        }
    }

    /// Lets the loaded rows go; what waits for them asks again.
    fn drop_copy(&mut self) {
        if let Some(asking) = self.copy.take().and_then(|copy| copy.asking) {
            self.inner.cancel(asking);
        }
        self.answer_waiting();
    }
}

/// A request's reply carrying an error.
fn failed(request: &SourceRequest, error: SourceError) -> SourceReply {
    match request {
        SourceRequest::Facet(_) => SourceReply::Facet(Err(error)),
        SourceRequest::Find(_) => SourceReply::Found(Err(error)),
        SourceRequest::Pivot(_) => SourceReply::Pivot(Err(error)),
        SourceRequest::Apply(_) => SourceReply::Applied(Err(error)),
        _ => SourceReply::Page(Err(error)),
    }
}

impl<S: PagedSource> PagedSource for HybridSource<S> {
    fn schema(&self) -> &[ColumnSpec] {
        self.inner.schema()
    }

    fn capabilities(&self) -> Capabilities {
        let can = self.inner.capabilities();
        Capabilities {
            filter: true,
            search: true,
            search_options: true,
            sort: true,
            group: true,
            aggregate: true,
            facet: true,
            find: true,
            pivot: true,
            tree: true,
            ..can
        }
    }

    fn start(&mut self, id: RequestId, request: SourceRequest) {
        if let SourceRequest::Apply(edits) = &request {
            self.sent.push((id, edits.clone()));
            return self.inner.start(id, request);
        }
        if self.passes(&request) {
            return self.inner.start(id, request);
        }
        let Some(query) = Self::query_of(&request) else { return };
        let split = self.split(&query.clone());
        if let Some(reply) = self.answer_here(&split, &request) {
            self.answers.push_back((id, reply));
            return;
        }
        self.load(&split.source);
        self.waiting.push((id, request));
    }

    fn cancel(&mut self, id: RequestId) {
        let before = self.waiting.len();
        self.waiting.retain(|(waiting, _)| *waiting != id);
        if self.waiting.len() == before {
            self.inner.cancel(id);
        }
    }

    fn poll(&mut self) -> Vec<(RequestId, SourceReply)> {
        for (id, reply) in self.inner.poll() {
            if self.copy.as_ref().is_some_and(|copy| copy.asking == Some(id)) {
                self.took_block(reply);
                continue;
            }
            if id.0 > self.next_load {
                // A block of rows no longer wanted.
                continue;
            }
            if let Some(at) = self.sent.iter().position(|(sent, _)| *sent == id) {
                self.sent.remove(at);
                if let SourceReply::Applied(Ok(changes)) = &reply {
                    self.follow(&changes.clone());
                }
            }
            self.answers.push_back((id, reply));
        }
        self.answers.drain(..).collect()
    }

    fn changes(&mut self) -> Vec<Change> {
        let changes = self.inner.changes();
        if !changes.is_empty() {
            self.follow(&changes);
        }
        changes
    }

    fn pushes_down(&self, name: &str) -> bool {
        self.inner.pushes_down(name)
    }
}
