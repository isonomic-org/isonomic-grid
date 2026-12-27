// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The data source contract for rows that live elsewhere: the same
//! requests and answers as [`DataSource`], asked now and answered
//! later.

use std::collections::VecDeque;

use crate::{
    Capabilities, Change, ColumnSpec, DataSource, Edit, Facet, FacetRequest, FetchRequest,
    FindReply, FindRequest, Page, PivotResult, SourceError, ViewQuery,
};

/// Names one request to a [`PagedSource`], so its answer is known
/// when it comes.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct RequestId(pub u64);

/// What a grid asks of a [`PagedSource`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum SourceRequest {
    /// One window of rows.
    Fetch(Box<FetchRequest>),
    /// Edits to apply in order, all or nothing.
    Apply(Vec<Edit>),
    /// A column's distinct values with their counts. Asked only of a
    /// source whose capabilities say `facet`.
    Facet(Box<FacetRequest>),
    /// The next cell holding a text. Asked only of a source whose
    /// capabilities say `find`.
    Find(Box<FindRequest>),
    /// A query's pivot, whole. Asked only of a source whose
    /// capabilities say `pivot`.
    Pivot(Box<ViewQuery>),
    /// Changes to a window of rows, pushed as they happen through
    /// [`PagedSource::changes`] until the request is cancelled
    /// ([`PagedSource::cancel`]). Asked only when the host turns
    /// subscriptions on; a source that does not push answers
    /// [`SourceReply::Subscribed`] with [`SourceError::Unsupported`],
    /// and the rows are fetched as before.
    Subscribe(Box<SubscribeRequest>),
}

/// The rows a [`SourceRequest::Subscribe`] asks to hear changes to:
/// a window of a query's rows, by position, the ones on screen and a
/// margin around them.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct SubscribeRequest {
    /// The view the rows come from.
    pub query: ViewQuery,
    /// Which rows, by position.
    pub rows: std::ops::Range<usize>,
}

impl SubscribeRequest {
    /// A window of a query's rows.
    pub fn new(query: ViewQuery, rows: std::ops::Range<usize>) -> Self {
        Self { query, rows }
    }
}

/// A [`PagedSource`]'s answer to a [`SourceRequest`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum SourceReply {
    /// The rows a fetch asked for, or why there are none.
    Page(Result<Page, SourceError>),
    /// What a batch of edits changed, or why it changed nothing.
    Applied(Result<Vec<Change>, SourceError>),
    /// A column's values, or why there are none.
    Facet(Result<Facet, SourceError>),
    /// The cell found, or why none was looked for.
    Found(Result<FindReply, SourceError>),
    /// A query's pivot, laid out, or why there is none.
    Pivot(Result<PivotResult, SourceError>),
    /// A subscription is live, or why it is not.
    Subscribed(Result<(), SourceError>),
}

/// Where a grid's rows come from when fetching them takes time: a
/// database, a service, a file read in pieces.
///
/// Nothing here waits. [`start`](Self::start) hands a request over and
/// returns; the host does the work however it likes and keeps the
/// answer until [`poll`](Self::poll) collects it. The host tells the
/// grid to poll when an answer is in.
///
/// A source runs the query itself and follows the shared semantics:
/// nulls sort last in both directions, not-a-number sorts after
/// numbers and before nulls, ties break by row ID, search ignores
/// case and accents. Row IDs are stable and never reused.
///
/// Facets and find are asked only of a source whose capabilities say
/// so; a source that gets one anyway answers it with
/// [`SourceError::Unsupported`].
///
/// # Example
///
/// A source that hands each request to the host's own worker and
/// keeps the answers until the grid collects them:
///
/// ```
/// use grid_core::*;
///
/// struct Remote {
///     schema: Vec<ColumnSpec>,
///     /// Requests for the host's worker to send on.
///     outbox: Vec<(RequestId, SourceRequest)>,
///     /// Answers back from the worker.
///     inbox: Vec<(RequestId, SourceReply)>,
/// }
///
/// impl PagedSource for Remote {
///     fn schema(&self) -> &[ColumnSpec] {
///         &self.schema
///     }
///     fn capabilities(&self) -> Capabilities {
///         Capabilities { filter: true, sort: true, exact_count: true, ..Default::default() }
///     }
///     fn start(&mut self, id: RequestId, request: SourceRequest) {
///         self.outbox.push((id, request));
///     }
///     fn poll(&mut self) -> Vec<(RequestId, SourceReply)> {
///         std::mem::take(&mut self.inbox)
///     }
/// }
///
/// let mut source = Remote {
///     schema: vec![ColumnSpec::new("name", "Name", ColumnType::Text)],
///     outbox: Vec::new(),
///     inbox: Vec::new(),
/// };
/// let fetch = FetchRequest::new(ViewQuery::default(), Vec::new(), PageRequest::Range(0..50));
/// source.start(RequestId(1), SourceRequest::Fetch(Box::new(fetch)));
/// assert!(source.poll().is_empty()); // nothing has come back yet
///
/// // The worker answers later.
/// let page = Page::new(vec![PageRow::Data { id: RowId(7), values: vec![Value::text("Ada")] }], Count::Exact(1));
/// source.inbox.push((RequestId(1), SourceReply::Page(Ok(page))));
/// assert_eq!(source.poll().len(), 1);
/// ```
pub trait PagedSource {
    /// The columns, in order.
    fn schema(&self) -> &[ColumnSpec];
    /// What the source does itself.
    fn capabilities(&self) -> Capabilities;
    /// Begins a request. Must not block.
    fn start(&mut self, id: RequestId, request: SourceRequest);
    /// The answer to a request is no longer wanted. The source may
    /// drop the work; an answer it gives anyway is ignored.
    fn cancel(&mut self, _id: RequestId) {}
    /// The answers that have arrived since the last call, each once.
    fn poll(&mut self) -> Vec<(RequestId, SourceReply)>;
    /// Changes other parties made since the last call. A source that
    /// cannot list them says [`Change::Reset`].
    fn changes(&mut self) -> Vec<Change> {
        Vec::new()
    }
    /// Whether the source runs the named filter or aggregation
    /// ([`crate::Functions`]) itself. None by default: a query naming
    /// one it does not run is refused for this source.
    fn pushes_down(&self, _name: &str) -> bool {
        false
    }
    /// Whether the source sorts by the named comparator
    /// ([`crate::Comparators`]) itself, for a sort by a column that
    /// names one ([`crate::ColumnSpec::comparator`], followed through
    /// [`crate::ColumnSpec::sort_by`]). None by default: a sort by
    /// such a column is refused for this source with
    /// [`SourceError::UnknownFunction`], and the view does not offer it.
    fn sorts_by(&self, _comparator: &str) -> bool {
        false
    }
}

/// Any [`DataSource`] as a [`PagedSource`]: each request is answered
/// by the next [`PagedSource::poll`].
pub struct Immediate<S> {
    source: S,
    answers: VecDeque<(RequestId, SourceReply)>,
    /// Changes made underneath, held for the grid to hear of.
    others: Vec<Change>,
}

impl<S: DataSource> Immediate<S> {
    /// A paged source over a source that answers at once.
    pub fn new(source: S) -> Self {
        Self { source, answers: VecDeque::new(), others: Vec::new() }
    }

    /// The source underneath.
    pub fn source(&self) -> &S {
        &self.source
    }

    /// The source underneath, to change it as another party would.
    pub fn source_mut(&mut self) -> &mut S {
        &mut self.source
    }
}

impl<S: DataSource> PagedSource for Immediate<S> {
    fn schema(&self) -> &[ColumnSpec] {
        self.source.schema()
    }

    fn capabilities(&self) -> Capabilities {
        self.source.capabilities()
    }

    fn start(&mut self, id: RequestId, request: SourceRequest) {
        let reply = match request {
            SourceRequest::Fetch(request) => SourceReply::Page(self.source.fetch(&request)),
            SourceRequest::Apply(edits) => {
                self.others.extend(self.source.changes());
                let applied = self.source.apply(&edits);
                // The grid hears of its own edits in the answer.
                drop(self.source.changes());
                SourceReply::Applied(applied)
            }
            SourceRequest::Facet(request) => SourceReply::Facet(self.source.facet(&request)),
            SourceRequest::Find(request) => SourceReply::Found(self.source.find(&request)),
            SourceRequest::Pivot(query) => SourceReply::Pivot(self.source.pivot(&query)),
            // A source that answers at once has nothing to push.
            SourceRequest::Subscribe(_) => {
                SourceReply::Subscribed(Err(SourceError::Unsupported("subscriptions")))
            }
        };
        self.answers.push_back((id, reply));
    }

    fn cancel(&mut self, id: RequestId) {
        // An edit already made is still answered.
        self.answers
            .retain(|(answer, reply)| *answer != id || matches!(reply, SourceReply::Applied(_)));
    }

    fn poll(&mut self) -> Vec<(RequestId, SourceReply)> {
        self.answers.drain(..).collect()
    }

    fn changes(&mut self) -> Vec<Change> {
        self.others.extend(self.source.changes());
        std::mem::take(&mut self.others)
    }
}
