// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A paged source for tests and demos: any source that answers at
//! once, made to answer after a set time on a clock the test moves.

use std::cell::RefCell;
use std::rc::Rc;

use grid_core::{
    Capabilities, Change, ColumnSpec, Count, DataSource, PagedSource, RequestId, SourceError,
    SourceReply, SourceRequest,
};

struct Inner<S> {
    source: S,
    now: u64,
    latency: u64,
    /// Requests begun and not yet answered, with when each is due.
    waiting: Vec<(u64, RequestId, SourceRequest)>,
    started: Vec<(RequestId, SourceRequest)>,
    cancelled: Vec<RequestId>,
    fetch_error: Option<String>,
    edit_error: Option<String>,
    subscribe_error: Option<String>,
    hide_count: bool,
    seek: bool,
    /// Changes made underneath, held for the grid to hear of.
    others: Vec<Change>,
}

/// A [`DataSource`] behind a delay. Every request is answered
/// `latency` milliseconds after it starts, on a clock that only
/// [`advance`](Self::advance) moves: no timer, no thread.
///
/// Clones share one source, so a test keeps one and gives the grid
/// the other.
///
/// ```
/// use grid_core::*;
/// use grid_query::{DelayedSource, MemorySource};
///
/// let mut table = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
/// table.push(&[Value::Int(1)])?;
/// let mut source = DelayedSource::new(MemorySource::new(table), 100);
///
/// let fetch = FetchRequest::new(ViewQuery::default(), Vec::new(), PageRequest::Range(0..10));
/// source.start(RequestId(1), SourceRequest::Fetch(Box::new(fetch)));
/// source.advance(99);
/// assert!(source.poll().is_empty());
/// source.advance(1);
/// assert_eq!(source.poll().len(), 1);
/// # Ok::<(), SourceError>(())
/// ```
pub struct DelayedSource<S> {
    inner: Rc<RefCell<Inner<S>>>,
    schema: Vec<ColumnSpec>,
}

impl<S> Clone for DelayedSource<S> {
    fn clone(&self) -> Self {
        Self { inner: self.inner.clone(), schema: self.schema.clone() }
    }
}

impl<S: DataSource> DelayedSource<S> {
    /// A source that answers `latency` milliseconds after it is
    /// asked.
    pub fn new(source: S, latency: u64) -> Self {
        let schema = source.schema().to_vec();
        let inner = Inner {
            source,
            now: 0,
            latency,
            waiting: Vec::new(),
            started: Vec::new(),
            cancelled: Vec::new(),
            fetch_error: None,
            subscribe_error: None,
            edit_error: None,
            hide_count: false,
            seek: false,
            others: Vec::new(),
        };
        Self { inner: Rc::new(RefCell::new(inner)), schema }
    }

    /// Moves the clock on by `ms` milliseconds.
    pub fn advance(&self, ms: u64) {
        let mut inner = self.inner.borrow_mut();
        inner.now = inner.now.saturating_add(ms);
    }

    /// The clock, in milliseconds.
    pub fn now(&self) -> u64 {
        self.inner.borrow().now
    }

    /// Changes how long later requests take.
    pub fn set_latency(&self, ms: u64) {
        self.inner.borrow_mut().latency = ms;
    }

    /// Makes fetches, facets and finds fail with this reason, until
    /// `None`.
    pub fn fail_fetches(&self, reason: Option<&str>) {
        self.inner.borrow_mut().fetch_error = reason.map(str::to_owned);
    }

    /// Makes subscriptions fail with this reason, until `None`.
    /// Otherwise a subscription is taken.
    pub fn fail_subscriptions(&self, reason: Option<&str>) {
        self.inner.borrow_mut().subscribe_error = reason.map(str::to_owned);
    }

    /// Makes batches of edits fail with this reason, until `None`.
    pub fn fail_edits(&self, reason: Option<&str>) {
        self.inner.borrow_mut().edit_error = reason.map(str::to_owned);
    }

    /// Makes pages say the row count is unknown, as a source that
    /// cannot count does.
    pub fn hide_count(&self, hide: bool) {
        self.inner.borrow_mut().hide_count = hide;
    }

    /// Makes the source say it prefers rows by key, so that blocks
    /// next to loaded rows are asked for after or before them.
    pub fn prefer_seek(&self, seek: bool) {
        self.inner.borrow_mut().seek = seek;
    }

    /// Reads or changes the source underneath, as another party
    /// would. The grid hears of the changes at its next poll.
    pub fn with<R>(&self, f: impl FnOnce(&mut S) -> R) -> R {
        let mut inner = self.inner.borrow_mut();
        let out = f(&mut inner.source);
        let changes = inner.source.changes();
        inner.others.extend(changes);
        out
    }

    /// Every request begun so far, oldest first.
    pub fn started(&self) -> Vec<(RequestId, SourceRequest)> {
        self.inner.borrow().started.clone()
    }

    /// Every request cancelled so far.
    pub fn cancelled(&self) -> Vec<RequestId> {
        self.inner.borrow().cancelled.clone()
    }

    /// How many requests are begun and not answered.
    pub fn waiting(&self) -> usize {
        self.inner.borrow().waiting.len()
    }
}

impl<S: DataSource> Inner<S> {
    fn answer(&mut self, request: SourceRequest) -> SourceReply {
        match request {
            SourceRequest::Fetch(request) => {
                if let Some(reason) = &self.fetch_error {
                    return SourceReply::Page(Err(SourceError::Failed(reason.clone())));
                }
                let mut page = self.source.fetch(&request);
                if let (true, Ok(page)) = (self.hide_count, &mut page) {
                    page.count = Count::Unknown;
                }
                SourceReply::Page(page)
            }
            SourceRequest::Apply(edits) => {
                if let Some(reason) = &self.edit_error {
                    return SourceReply::Applied(Err(SourceError::Failed(reason.clone())));
                }
                let before = self.source.changes();
                self.others.extend(before);
                let applied = self.source.apply(&edits);
                // The grid hears of its own edits in the answer.
                drop(self.source.changes());
                SourceReply::Applied(applied)
            }
            SourceRequest::Facet(request) => SourceReply::Facet(match &self.fetch_error {
                Some(reason) => Err(SourceError::Failed(reason.clone())),
                None => self.source.facet(&request),
            }),
            SourceRequest::Find(request) => SourceReply::Found(match &self.fetch_error {
                Some(reason) => Err(SourceError::Failed(reason.clone())),
                None => self.source.find(&request),
            }),
            SourceRequest::Pivot(query) => SourceReply::Pivot(match &self.fetch_error {
                Some(reason) => Err(SourceError::Failed(reason.clone())),
                None => self.source.pivot(&query),
            }),
            SourceRequest::Subscribe(_) => SourceReply::Subscribed(match &self.subscribe_error {
                Some(reason) => Err(SourceError::Failed(reason.clone())),
                None => Ok(()),
            }),
            // A request of a kind added later: refused, not answered
            // as something else.
            _ => SourceReply::Page(Err(SourceError::Unsupported("this request"))),
        }
    }
}

impl<S: DataSource> PagedSource for DelayedSource<S> {
    fn schema(&self) -> &[ColumnSpec] {
        &self.schema
    }

    fn capabilities(&self) -> Capabilities {
        let inner = self.inner.borrow();
        let can = inner.source.capabilities();
        let seek = can.seek || inner.seek;
        Capabilities { exact_count: can.exact_count && !inner.hide_count, seek, ..can }
    }

    fn start(&mut self, id: RequestId, request: SourceRequest) {
        let mut inner = self.inner.borrow_mut();
        let due = inner.now.saturating_add(inner.latency);
        inner.started.push((id, request.clone()));
        inner.waiting.push((due, id, request));
    }

    fn cancel(&mut self, id: RequestId) {
        let mut inner = self.inner.borrow_mut();
        inner.cancelled.push(id);
        // Edits on their way are made all the same.
        inner.waiting.retain(|(_, waiting, request)| {
            *waiting != id || matches!(request, SourceRequest::Apply(_))
        });
    }

    fn poll(&mut self) -> Vec<(RequestId, SourceReply)> {
        let mut inner = self.inner.borrow_mut();
        let now = inner.now;
        let (due, waiting): (Vec<_>, Vec<_>) =
            std::mem::take(&mut inner.waiting).into_iter().partition(|(due, ..)| *due <= now);
        inner.waiting = waiting;
        due.into_iter().map(|(_, id, request)| (id, inner.answer(request))).collect()
    }

    fn changes(&mut self) -> Vec<Change> {
        let mut inner = self.inner.borrow_mut();
        let changes = inner.source.changes();
        inner.others.extend(changes);
        std::mem::take(&mut inner.others)
    }
}
