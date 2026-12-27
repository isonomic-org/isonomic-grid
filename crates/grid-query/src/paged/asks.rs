// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a view asks of a paged source besides the rows on screen: a
//! column's facet, the next cell holding a text, and every row of a
//! span gathered for a copy or an export. Each is answered by a later
//! poll, like a fetch.

use std::collections::{BTreeMap, HashMap};
use std::ops::Range;

use grid_core::{
    Count, Facet, FacetRequest, FetchRequest, FindReply, FindRequest, Page, PageRequest, PageRow,
    RequestId, SourceError, SourceReply, SourceRequest, Value, ViewQuery,
};

use super::cache::{PagedRow, row_bytes};
use super::groups::PagedGroup;
use super::{PagedRows, Polled};

/// A source's answer to something asked with [`PagedRows::ask_facet`],
/// [`PagedRows::ask_find`] or [`PagedRows::gather`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Answer {
    /// A column's values with their counts.
    Facet(Result<Facet, SourceError>),
    /// The cell a find moved to.
    Found(Result<FindReply, SourceError>),
    /// Every row of the span gathered, in order, as the view shows
    /// them; or why not one is given.
    Rows(Result<Vec<PagedRow>, SourceError>),
    /// A query's pivot, laid out by the source.
    Pivot(Result<Box<grid_core::PivotResult>, SourceError>),
}

/// What a facet, find or pivot waiting for its answer asked.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Lookup {
    Facet,
    Find,
    Pivot,
}

/// Rows being gathered: the pages asked for and those in.
struct Gathering {
    span: Range<usize>,
    /// For a group's rows, the query cut to the group's level and the
    /// group's path; `None` gathers the view's own rows.
    group: Option<(ViewQuery, Vec<Value>)>,
    /// Pages in, by their first row.
    pages: BTreeMap<usize, Vec<PagedRow>>,
    /// Pages asked for and not in: their first row and how many.
    waiting: HashMap<RequestId, (usize, usize)>,
    /// The next row to ask for.
    next: usize,
    /// The rest of pages that came back short, to ask for again.
    again: Vec<(usize, usize)>,
    bytes: usize,
    /// Where a page that came back short, under a count not known,
    /// says the rows end, and the request of the page that found it.
    end: Option<(usize, u64)>,
}

#[derive(Default)]
pub(super) struct Asks {
    /// Facets and finds waiting, each with whether it is a find.
    lookups: HashMap<RequestId, Lookup>,
    gathers: BTreeMap<RequestId, Gathering>,
    /// Which gather each page fetch belongs to.
    pages: HashMap<RequestId, RequestId>,
    /// Answers known without the source, for the next poll.
    pub(super) ready: Vec<(RequestId, Answer)>,
}

impl Asks {
    pub(super) fn is_empty(&self) -> bool {
        self.lookups.is_empty() && self.gathers.is_empty() && self.ready.is_empty()
    }
}

/// Why a gather stopped: the rows moved under it.
const MOVED: &str = "the rows changed while they were being gathered";

impl PagedRows {
    /// Asks the source for a column's distinct values with their
    /// counts, over the whole result of the request's query. Refused
    /// at once when the source's capabilities do not say `facet`.
    pub fn ask_facet(&mut self, request: FacetRequest) -> Result<RequestId, SourceError> {
        if !self.capabilities().facet {
            return Err(SourceError::Unsupported("listing a column's values"));
        }
        self.check(&request.query)?;
        let id = self.id();
        self.asks.lookups.insert(id, Lookup::Facet);
        self.source.start(id, SourceRequest::Facet(Box::new(request)));
        Ok(id)
    }

    /// Asks the source for the next cell, in reading order, whose
    /// text holds the request's needle, over the whole result of its
    /// query. Refused at once when the source's capabilities do not
    /// say `find`.
    pub fn ask_find(&mut self, request: FindRequest) -> Result<RequestId, SourceError> {
        if !self.capabilities().find {
            return Err(SourceError::Unsupported("finding in rows not loaded"));
        }
        self.check(&request.query)?;
        let id = self.id();
        self.asks.lookups.insert(id, Lookup::Find);
        self.source.start(id, SourceRequest::Find(Box::new(request)));
        Ok(id)
    }

    /// Asks the source for a query's pivot over the whole result. The
    /// answer comes from [`poll`](Self::poll) as [`Answer::Pivot`].
    /// Refused at once when the source's capabilities do not say
    /// `pivot`, for a query with no pivot, or for a stage of it the
    /// source does not run.
    pub fn ask_pivot(&mut self, query: ViewQuery) -> Result<RequestId, SourceError> {
        if !self.capabilities().pivot {
            return Err(SourceError::Unsupported("pivot"));
        }
        if query.pivot.is_none() {
            return Err(SourceError::Refused("the query has no pivot"));
        }
        self.check(&ViewQuery { pivot: None, ..query.clone() })?;
        let id = self.id();
        self.asks.lookups.insert(id, Lookup::Pivot);
        self.source.start(id, SourceRequest::Pivot(Box::new(query)));
        Ok(id)
    }

    /// Asks the source for every row of a span of the current query,
    /// in pages of a block, a few at a time. The answer is all of them
    /// or an error: a page refused, the rows' bytes past the cache's
    /// budget, or a new query or reload meanwhile. A cell changed
    /// elsewhere on a row already gathered keeps its gathered value. A span
    /// past the end ends at it. Refused at once past
    /// [`PagedConfig::max_gather_rows`](super::PagedConfig::max_gather_rows).
    pub fn gather(&mut self, span: Range<usize>) -> Result<RequestId, SourceError> {
        if span.len() > self.config.max_gather_rows {
            return Err(SourceError::Limit("rows gathered at once"));
        }
        if self.groups.is_some() {
            let why = "rows not loaded cannot be fetched while a paged view is grouped";
            return Err(SourceError::Refused(why));
        }
        self.start_gather(span, None)
    }

    /// Asks the source for every data row a group holds, open or
    /// closed, in the view's order, as [`gather`](Self::gather) asks
    /// for a span: the query cut to the group's level, so a group
    /// whose rows are groups gives the data rows under them all. The
    /// answer is [`Answer::Rows`]. Refused at once when the view is
    /// not grouped, the group's path is empty or deeper than the
    /// grouping, or the group holds more rows than
    /// [`PagedConfig::max_gather_rows`](super::PagedConfig::max_gather_rows).
    pub fn gather_group(&mut self, group: &PagedGroup) -> Result<RequestId, SourceError> {
        let path = group.path.clone();
        if self.groups.is_none() || path.is_empty() || path.len() > self.query.group_by.len() {
            return Err(SourceError::Refused("no such group in the view"));
        }
        if group.count > self.config.max_gather_rows {
            return Err(SourceError::Limit("rows gathered at once"));
        }
        let mut query = self.query.clone();
        query.group_by.truncate(path.len());
        query.expanded = grid_core::Expansion::All;
        self.start_gather(0..group.count, Some((query, path)))
    }

    fn start_gather(
        &mut self,
        span: Range<usize>,
        group: Option<(ViewQuery, Vec<Value>)>,
    ) -> Result<RequestId, SourceError> {
        let id = self.id();
        let gathering = Gathering {
            next: span.start,
            span,
            group,
            pages: BTreeMap::new(),
            waiting: HashMap::new(),
            again: Vec::new(),
            bytes: 0,
            end: None,
        };
        if gathering.span.is_empty() {
            self.asks.ready.push((id, Answer::Rows(Ok(Vec::new()))));
            return Ok(id);
        }
        self.asks.gathers.insert(id, gathering);
        self.gather_more(id);
        Ok(id)
    }

    /// The answer to something asked is no longer wanted.
    pub fn forget(&mut self, id: RequestId) {
        if self.asks.lookups.remove(&id).is_some() {
            self.source.cancel(id);
        }
        if let Some(gathering) = self.asks.gathers.remove(&id) {
            for page in gathering.waiting.into_keys() {
                self.asks.pages.remove(&page);
                self.source.cancel(page);
            }
        }
    }

    /// The most rows [`gather`](Self::gather) takes at once.
    pub fn max_gather_rows(&self) -> usize {
        self.config.max_gather_rows
    }

    /// The positions of the rows loaded, in order, within the rows
    /// laid out. In a grouped view, the data rows of open groups.
    pub fn loaded_positions(&self) -> Vec<usize> {
        if let Some(tree) = &self.groups {
            return tree.data_positions();
        }
        let rows = self.row_count();
        let mut positions = self.cache.positions();
        positions.retain(|at| *at < rows);
        positions
    }

    /// Whether anything asked is still waiting for its answer.
    pub fn is_asking(&self) -> bool {
        !self.asks.is_empty() || self.subscription_waits()
    }

    /// Every gather fails, at the next poll: the rows it counted on
    /// have moved.
    pub(super) fn drop_gathers(&mut self) {
        let ids: Vec<RequestId> = self.asks.gathers.keys().copied().collect();
        for id in ids {
            self.forget(id);
            let moved = Answer::Rows(Err(SourceError::Failed(MOVED.to_owned())));
            self.asks.ready.push((id, moved));
        }
    }

    /// A reply in the shape the request under its ID waits for: one
    /// of another kind, as a source answers a request it does not
    /// know, becomes that request's failure, so nothing waits for good.
    pub(super) fn reshape(&self, id: RequestId, reply: SourceReply) -> SourceReply {
        let error = match &reply {
            SourceReply::Page(Err(error))
            | SourceReply::Applied(Err(error))
            | SourceReply::Facet(Err(error))
            | SourceReply::Found(Err(error))
            | SourceReply::Pivot(Err(error))
            | SourceReply::Subscribed(Err(error)) => error.clone(),
            _ => SourceError::Unsupported("a reply of another kind"),
        };
        // A subscription answered with another kind fails, rather
        // than waiting for good.
        if self.is_subscribing(id) {
            return match reply {
                SourceReply::Subscribed(_) => reply,
                _ => SourceReply::Subscribed(Err(error)),
            };
        }
        let fetched = self.fetches.contains_key(&id)
            || self.asks.pages.contains_key(&id)
            || self.groups.as_ref().is_some_and(|tree| tree.fetches.contains_key(&id));
        match (&reply, self.asks.lookups.get(&id)) {
            (SourceReply::Page(_), _) if fetched => reply,
            _ if fetched => SourceReply::Page(Err(error)),
            (SourceReply::Applied(_), _) if self.sent.contains_key(&id) => reply,
            _ if self.sent.contains_key(&id) => SourceReply::Applied(Err(error)),
            (SourceReply::Facet(_), Some(Lookup::Facet))
            | (SourceReply::Found(_), Some(Lookup::Find))
            | (SourceReply::Pivot(_), Some(Lookup::Pivot)) => reply,
            (_, Some(Lookup::Facet)) => SourceReply::Facet(Err(error)),
            (_, Some(Lookup::Find)) => SourceReply::Found(Err(error)),
            (_, Some(Lookup::Pivot)) => SourceReply::Pivot(Err(error)),
            (_, None) => reply,
        }
    }

    /// Takes in an answer that is not to a fetch of the rows shown.
    pub(super) fn answer(&mut self, id: RequestId, reply: SourceReply, polled: &mut Polled) {
        let answer = match reply {
            SourceReply::Facet(facet) => Answer::Facet(facet),
            SourceReply::Found(found) => Answer::Found(found),
            SourceReply::Pivot(pivot) => Answer::Pivot(pivot.map(Box::new)),
            SourceReply::Subscribed(outcome) => return self.subscribed_reply(id, outcome),
            SourceReply::Page(page) => return self.gathered(id, page, polled),
            // Edits are settled in `poll`. A reply of a kind added to
            // the contract later is routed here once this window asks
            // for it; until then `reshape` has made any reply to a
            // request waiting here one of the kind it waits for.
            _ => return,
        };
        if self.asks.lookups.remove(&id).is_some() {
            polled.answers.push((id, answer));
        }
    }

    fn gathered(&mut self, page: RequestId, reply: Result<Page, SourceError>, polled: &mut Polled) {
        let Some(id) = self.asks.pages.remove(&page) else { return };
        let page_id = page.0;
        let width = self.source.schema().len();
        let budget = self.config.max_bytes;
        let Some(gathering) = self.asks.gathers.get_mut(&id) else { return };
        let Some((start, asked)) = gathering.waiting.remove(&page) else { return };
        let failed = |why: SourceError| Some(Err(why));
        let outcome = match reply {
            Err(error) => failed(error),
            Ok(page) => {
                let mut rows = Vec::with_capacity(page.rows.len().min(asked));
                let mut flat = true;
                for row in page.rows.into_iter().take(asked) {
                    match row {
                        PageRow::Data { id, mut values } => {
                            values.resize(width, Value::Null);
                            rows.push(PagedRow { id, values, tree: None });
                        }
                        _ => flat = false,
                    }
                }
                let end = match page.count {
                    Count::Exact(total) => total,
                    _ if rows.len() < asked => {
                        let end = start + rows.len();
                        // The smallest end, with the request of the page
                        // that found it: the latest of those that did.
                        gathering.end = Some(match gathering.end {
                            Some((at, by)) if at < end => (at, by),
                            Some((at, by)) if at == end => (at, by.max(page_id)),
                            _ => (end, page_id),
                        });
                        end
                    }
                    _ => usize::MAX,
                };
                gathering.bytes += rows.iter().map(row_bytes).sum::<usize>();
                if !flat {
                    failed(SourceError::Unsupported("group rows in a page of flat rows"))
                } else if gathering.bytes > budget {
                    failed(SourceError::Limit("bytes gathered at once"))
                } else if rows.is_empty() && start < end.min(gathering.span.end) {
                    failed(SourceError::Failed("a page of rows came back empty".to_owned()))
                } else {
                    let got = rows.len();
                    if got < asked && start + got < end {
                        // Pages may be sized by bytes: ask for the rest.
                        gathering.again.push((start + got, asked - got));
                    }
                    gathering.span.end = gathering.span.end.min(end);
                    gathering.pages.insert(start, rows);
                    None
                }
            }
        };
        if let Some(outcome) = outcome {
            self.forget(id);
            polled.answers.push((id, Answer::Rows(outcome)));
            return;
        }
        self.gather_more(id);
        let Some(gathering) = self.asks.gathers.get(&id) else { return };
        let done = gathering.waiting.is_empty() && gathering.again.is_empty();
        if done && gathering.next >= gathering.span.end {
            let Some(gathering) = self.asks.gathers.remove(&id) else { return };
            // The end a short page found is the view's end too, as a
            // fetch finds it, so rows past it are no longer laid out.
            // A page asked before a find said rows are there cannot end
            // the rows short of them; one asked after says what holds now.
            if let Some((end, asked)) = gathering.end
                && gathering.group.is_none()
                && self.groups.is_none()
                && !matches!(self.count, Count::Exact(_))
            {
                let holds = match self.known {
                    Some((floor, since)) if end < floor => {
                        let newer = asked > since;
                        if newer {
                            self.known = None;
                        }
                        newer
                    }
                    _ => true,
                };
                if holds {
                    let end = self.end.map_or(end, |at| at.min(end));
                    self.end = Some(end);
                    self.cache.truncate(end);
                    self.version += 1;
                    polled.loaded = true;
                }
            }
            let mut rows: Vec<PagedRow> = gathering.pages.into_values().flatten().collect();
            rows.truncate(gathering.span.len());
            // A loaded row shows the edits that wait on it.
            for row in &mut rows {
                if let Some(at) = self.position_of(row.id)
                    && let Some(loaded) = self.row(at)
                {
                    row.values.clone_from(&loaded.values);
                }
            }
            polled.answers.push((id, Answer::Rows(Ok(rows))));
        }
    }

    /// Asks for the gather's next pages, up to the fetches allowed.
    fn gather_more(&mut self, id: RequestId) {
        let size = self.config.block_rows;
        loop {
            let Some(gathering) = self.asks.gathers.get_mut(&id) else { return };
            if gathering.waiting.len() >= self.config.max_fetches {
                return;
            }
            let (next, asked) = match gathering.again.pop() {
                Some(rest) => rest,
                None if gathering.next < gathering.span.end => {
                    let next = gathering.next;
                    let asked = (gathering.span.end - next).min(size);
                    gathering.next = next + asked;
                    (next, asked)
                }
                None => return,
            };
            let (query, path) = match &gathering.group {
                Some((query, path)) => (query.clone(), path.clone()),
                None => (self.query.clone(), Vec::new()),
            };
            let page = self.id();
            if let Some(gathering) = self.asks.gathers.get_mut(&id) {
                gathering.waiting.insert(page, (next, asked));
            }
            self.asks.pages.insert(page, id);
            let range = PageRequest::Range(next..next + asked);
            let fetch = FetchRequest::new(query, path, range);
            self.source.start(page, SourceRequest::Fetch(Box::new(fetch)));
        }
    }
}
