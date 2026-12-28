// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a paged grid asks its source besides the rows on screen: a
//! column's values for its filter menu, and every row of a selection
//! or of the query for a copy or an export. Each answer comes with a
//! later [`GridState::poll_source`].

use grid_core::limits::{MAX_EXPORT_ROWS, MAX_FACET_VALUES};
use grid_core::{
    ColumnSpec, Count, Facet, FacetRequest, FindRequest, RequestId, SourceError, Value, ViewQuery,
};
use grid_formats::write_delimited;
use grid_formats::{Clip, ClipColumn, Export, ExportOptions, display_value, format_value};
use grid_query::{Answer, PagedRow};
use ui::Context;

use crate::clipboard::Copied;
use crate::paged_find::PagedFound;
use crate::state::{GridEvent, GridState};

/// What a grid knows of something it asked for.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Lookup<T> {
    /// Here it is.
    Ready(T),
    /// Asked, and not answered yet: ask again after a poll.
    Waiting,
    /// It cannot be had, and why.
    Unavailable(String),
}

/// What runs when a copy or an export is ready, or cannot be had.
type Done<T> = Box<dyn FnOnce(Result<T, String>, &mut Context<GridState>)>;

/// What the rows being gathered are for.
enum Gather {
    Copy {
        /// The columns copied, by their place in the schema, as they
        /// were shown when asked: one moved or hidden meanwhile is
        /// still the one copied.
        columns: Vec<usize>,
        /// Rows were left out past the limit.
        truncated: bool,
        done: Done<Copied>,
    },
    Export {
        options: ExportOptions,
        /// The columns shown when asked, by their place in the schema.
        columns: Vec<usize>,
        /// The most rows taken; with a count not known, as many coming
        /// back says there may be more.
        most: usize,
        /// The count says rows were left out.
        truncated: bool,
        done: Done<Export>,
    },
    /// An edit over rows not loaded, which runs once they are in.
    Edit(crate::paged_held::Waiting),
}

/// What a paged grid has asked its source and not heard back on.
#[derive(Default)]
pub(crate) struct Asks {
    facet: Option<(RequestId, FacetRequest)>,
    /// The last facet answered, for the request it answers.
    facet_ready: Option<(FacetRequest, Result<Facet, String>)>,
    pub(crate) find: Option<(RequestId, FindRequest, bool)>,
    pub(crate) found: Option<PagedFound>,
    /// Why a find was refused before the source was asked.
    pub(crate) refusal: Option<String>,
    gather: Option<(RequestId, Gather)>,
    /// A pivot asked of the source, with its query and what runs when
    /// it is in.
    pub(crate) pivot: Option<crate::pivot_ask::PivotAsk>,
    /// Rows fetched for an edit, while it runs over them.
    pub(crate) held: crate::paged_held::Held,
}

impl GridState {
    /// The values a shown column's filter menu lists, as
    /// [`facet`](Self::facet) gives them. A paged source is asked for
    /// them over every row of the query, loaded or not; until it
    /// answers they are [`Lookup::Waiting`], and a source that does not
    /// list values leaves them [`Lookup::Unavailable`].
    pub fn facet_lookup(&mut self, column: usize, needle: &str) -> Lookup<Facet> {
        let Some(paged) = self.paged.as_deref() else {
            return match self.facet(column, needle) {
                Some(facet) => Lookup::Ready(facet),
                None => Lookup::Unavailable("the column has no values to list".to_owned()),
            };
        };
        let Some(request) = self.facet_request(column, needle) else {
            return Lookup::Unavailable("the column's filters cannot be read".to_owned());
        };
        let asks = &paged.asks;
        if let Some((asked, answer)) = &asks.facet_ready
            && *asked == request
        {
            return match answer {
                Ok(facet) => Lookup::Ready(facet.clone()),
                Err(why) => Lookup::Unavailable(why.clone()),
            };
        }
        if asks.facet.as_ref().is_some_and(|(_, asked)| *asked == request) {
            return Lookup::Waiting;
        }
        let Some(paged) = self.paged.as_deref_mut() else { return Lookup::Waiting };
        if let Some((id, _)) = paged.asks.facet.take() {
            paged.rows.forget(id);
        }
        match paged.rows.ask_facet(request.clone()) {
            Ok(id) => {
                paged.asks.facet = Some((id, request));
                Lookup::Waiting
            }
            Err(error) => Lookup::Unavailable(unlisted(&error)),
        }
    }

    /// Forgets the values answered, so that the next lookup asks the
    /// source again: a menu opened anew counts the rows as they are.
    pub(crate) fn forget_facets(&mut self) {
        if let Some(paged) = self.paged.as_deref_mut() {
            paged.asks.facet_ready = None;
        }
    }

    fn facet_request(&self, column: usize, needle: &str) -> Option<FacetRequest> {
        let id = self.spec(column)?.id.clone();
        let others: Vec<_> =
            self.column_filters.iter().filter(|f| f.column != id).cloned().collect();
        let builder = self.builder_without_text(&id);
        let filter = self.combined(&others, builder.as_ref(), self.filter_context.as_ref()).ok()?;
        let query = ViewQuery { filter, search: self.query.search.clone(), ..ViewQuery::default() };
        let needle = needle.to_owned();
        Some(FacetRequest::new(query, id, &needle, MAX_FACET_VALUES))
    }

    /// Takes in what a paged source answered besides rows and edits.
    pub(crate) fn answered(&mut self, answers: Vec<(RequestId, Answer)>, cx: &mut Context<Self>) {
        for (id, answer) in answers {
            let Some(paged) = self.paged.as_deref_mut() else { return };
            match answer {
                Answer::Facet(facet) => {
                    if let Some((_, request)) = paged.asks.facet.take_if(|(at, _)| *at == id) {
                        let facet = facet.map_err(|error| unlisted(&error));
                        paged.asks.facet_ready = Some((request, facet));
                        cx.notify();
                    }
                }
                Answer::Found(found) => self.found_paged(id, found, cx),
                Answer::Rows(rows) => {
                    if let Some(rows) = self.group_rows_in(id, rows, cx) {
                        self.gathered(id, rows, cx);
                    }
                }
                Answer::Pivot(pivot) => self.pivoted(id, pivot, cx),
                // An answer of a kind added later is for no ask here.
                _ => {}
            }
        }
    }

    /// Like [`copy_cells`](Self::copy_cells), and over a paged source
    /// the rows of the range not loaded are fetched first, in pages;
    /// `done` gets the copy once every row is in, or why there is none.
    /// All or nothing: a page refused, more bytes than the cache's
    /// budget, or a new query or reload meanwhile gives no copy.
    /// Past the export limit or the source's gather limit
    /// ([`grid_query::PagedConfig::max_gather_rows`]), the first rows
    /// are copied and a [`GridEvent::Notice`] says so. When every row
    /// is at hand, `done` runs at once. A newer copy or export takes
    /// the place of one that waits, which gets an error.
    pub fn copy_cells_with(
        &mut self,
        cx: &mut Context<Self>,
        done: impl FnOnce(Result<Copied, String>, &mut Context<Self>) + 'static,
    ) {
        let Some(range) = self.selection.ranges.last().copied() else {
            return done(Ok(self.copy_cells(cx)), cx);
        };
        let ((top, bottom), columns) = (range.rows(), range.columns());
        let bottom = bottom.min(self.row_count().saturating_sub(1));
        if !self.is_paged() || self.all_loaded(&[(top, bottom)]) {
            return done(Ok(self.copy_cells(cx)), cx);
        }
        let Some(most) = self.paged.as_deref().map(|p| p.rows.max_gather_rows()) else { return };
        let most = most.clamp(1, MAX_EXPORT_ROWS);
        let end = bottom.min(top.saturating_add(most - 1));
        let (left, right) = columns;
        let columns = (left..=right).filter_map(|at| self.columns.get(at).copied()).collect();
        let gather = Gather::Copy { columns, truncated: end < bottom, done: Box::new(done) };
        self.gather_rows(top..end + 1, gather, cx);
    }

    /// Like [`export_text`](Self::export_text), and over a paged source
    /// every row of the query is fetched first, in pages; `done` gets
    /// the text once they are all in, or why there is none, all or
    /// nothing as [`copy_cells_with`](Self::copy_cells_with). Past the
    /// export limit or the source's gather limit the first rows are
    /// written and the export says it was cut short.
    pub fn export_text_with(
        &mut self,
        options: ExportOptions,
        cx: &mut Context<Self>,
        done: impl FnOnce(Result<Export, String>, &mut Context<Self>) + 'static,
    ) {
        let Some(paged) = self.paged.as_deref() else {
            return done(Ok(self.export_text(options)), cx);
        };
        let most = paged.rows.max_gather_rows().clamp(1, MAX_EXPORT_ROWS);
        let (rows, truncated) = match paged.rows.count() {
            Count::Exact(rows) => (rows.min(most), rows > most),
            _ => (most, false),
        };
        let columns = self.columns.clone();
        let gather = Gather::Export { options, columns, most, truncated, done: Box::new(done) };
        self.gather_rows(0..rows, gather, cx);
    }

    /// Whether every row of these spans of view rows is loaded.
    pub(crate) fn all_loaded(&self, spans: &[(usize, usize)]) -> bool {
        let Some(paged) = self.paged.as_deref() else { return true };
        let last = paged.rows.row_count().checked_sub(1);
        spans.iter().all(|(top, bottom)| {
            let Some(last) = last else { return true };
            // A group row has no cells to fetch: its text is at hand.
            let at_hand = |row| {
                paged.rows.row(row).is_some()
                    || paged.rows.group(row).is_some()
                    || paged.asks.held.id(row).is_some()
            };
            (*top..=(*bottom).min(last)).all(at_hand)
        })
    }

    /// Fetches the rows an edit waits for.
    pub(crate) fn gather_for_edit(
        &mut self,
        span: std::ops::Range<usize>,
        waiting: crate::paged_held::Waiting,
        cx: &mut Context<Self>,
    ) {
        self.gather_rows(span, Gather::Edit(waiting), cx);
    }

    fn gather_rows(
        &mut self,
        span: std::ops::Range<usize>,
        gather: Gather,
        cx: &mut Context<Self>,
    ) {
        let Some(paged) = self.paged.as_deref_mut() else { return };
        let older = paged.asks.gather.take();
        let asked = paged.rows.gather(span);
        if let Some((id, older)) = older {
            paged.rows.forget(id);
            older.fail("a newer copy, export or edit took its place".to_owned(), cx);
        }
        match asked {
            Ok(id) => {
                if let Some(paged) = self.paged.as_deref_mut() {
                    paged.asks.gather = Some((id, gather));
                }
            }
            Err(error) => gather.fail(error.to_string(), cx),
        }
    }

    fn gathered(
        &mut self,
        id: RequestId,
        rows: Result<Vec<PagedRow>, SourceError>,
        cx: &mut Context<Self>,
    ) {
        let Some(paged) = self.paged.as_deref_mut() else { return };
        let Some((_, gather)) = paged.asks.gather.take_if(|(at, _)| *at == id) else { return };
        let rows = match rows {
            Ok(rows) => rows,
            Err(error) => return gather.fail(error.to_string(), cx),
        };
        match gather {
            Gather::Copy { columns, truncated, done } => {
                let copied = self.copied_rows(&rows, &columns, truncated);
                if truncated {
                    let rows = copied.export.rows;
                    cx.emit(GridEvent::Notice(format!("only the first {rows} rows were copied")));
                }
                done(Ok(copied), cx);
            }
            Gather::Export { options, columns, most, truncated, done } => {
                let more = truncated || rows.len() >= most && !self.paged_count_exact();
                let export = self.exported_rows(&rows, &columns, options, more);
                done(Ok(export), cx);
            }
            Gather::Edit(waiting) => self.run_held(rows, waiting, cx),
        }
    }

    fn paged_count_exact(&self) -> bool {
        self.paged.as_deref().is_some_and(|paged| matches!(paged.rows.count(), Count::Exact(_)))
    }

    /// Columns by their place in the schema, with their specs.
    fn schema_specs(&self, columns: &[usize]) -> Vec<(usize, ColumnSpec)> {
        let specs = self.table().specs();
        columns.iter().filter_map(|at| Some((*at, specs.get(*at)?.clone()))).collect()
    }

    fn copied_rows(&self, rows: &[PagedRow], columns: &[usize], cut: bool) -> Copied {
        let columns = self.schema_specs(columns);
        let cell = |row: &PagedRow, schema: usize| row.values.get(schema).cloned();
        let lines = rows.iter().map(|row| {
            let text = |(schema, spec): &(usize, ColumnSpec)| {
                format_value(&cell(row, *schema).unwrap_or(Value::Null), spec)
            };
            columns.iter().map(text).collect::<Vec<String>>()
        });
        let text = write_delimited(lines, '\t');
        let clip = Clip {
            columns: columns.iter().map(|(_, spec)| ClipColumn::from(spec)).collect(),
            rows: rows
                .iter()
                .map(|row| {
                    columns
                        .iter()
                        .map(|(schema, _)| cell(row, *schema).unwrap_or(Value::Null))
                        .collect()
                })
                .collect(),
        };
        let export = Export::new(text, rows.len(), cut);
        Copied { export, clip: Some(clip) }
    }

    fn exported_rows(
        &self,
        rows: &[PagedRow],
        columns: &[usize],
        options: ExportOptions,
        cut: bool,
    ) -> Export {
        let columns = self.schema_specs(columns);
        let header =
            options.headers.then(|| columns.iter().map(|(_, spec)| spec.title.clone()).collect());
        let write = if options.formatted { display_value } else { format_value };
        let lines = header.into_iter().chain(rows.iter().map(|row| {
            let text = |(schema, spec): &(usize, ColumnSpec)| {
                write(row.values.get(*schema).unwrap_or(&Value::Null), spec)
            };
            columns.iter().map(text).collect::<Vec<String>>()
        }));
        Export::new(write_delimited(lines, options.delimiter), rows.len(), cut)
    }
}

impl Gather {
    fn fail(self, why: String, cx: &mut Context<GridState>) {
        match self {
            Self::Copy { done, .. } => done(Err(format!("could not copy: {why}")), cx),
            Self::Export { done, .. } => done(Err(format!("could not export: {why}")), cx),
            Self::Edit(waiting) => {
                let what = waiting.what;
                cx.emit(GridEvent::Refused(format!("could not {what}: {why}")));
            }
        }
    }
}

/// What a filter menu says when its values cannot be listed.
fn unlisted(error: &SourceError) -> String {
    match error {
        SourceError::Unsupported("listing a column's values") => {
            "the source does not list this column's values".to_owned()
        }
        error => format!("could not list the values: {error}"),
    }
}
