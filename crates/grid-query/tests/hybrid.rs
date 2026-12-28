// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A source that runs part of a query, the engine the rest over the
//! rows the source leaves, loaded whole.

use grid_core::*;
use grid_query::{
    DelayedSource, EngineStage, HybridConfig, HybridSource, MemorySource, SortFidelity,
};

/// A source that does only what it is told it can.
struct Limited {
    rows: MemorySource,
    can: Capabilities,
}

impl DataSource for Limited {
    fn schema(&self) -> &[ColumnSpec] {
        self.rows.schema()
    }
    fn capabilities(&self) -> Capabilities {
        self.can
    }
    fn fetch(&mut self, request: &FetchRequest) -> Result<Page, SourceError> {
        self.rows.fetch(request)
    }
    fn apply(&mut self, edits: &[Edit]) -> Result<Vec<Change>, SourceError> {
        self.rows.apply(edits)
    }
    fn changes(&mut self) -> Vec<Change> {
        self.rows.changes()
    }
}

fn table(rows: i64) -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    for n in 0..rows {
        let name = ["b", "A", "c"][(n % 3) as usize];
        drop(table.push(&[Value::text(name), Value::Int((n * 7) % rows)]));
    }
    table
}

fn filters_only() -> Capabilities {
    Capabilities { filter: true, edit: true, exact_count: true, ..Capabilities::default() }
}

type Source = DelayedSource<Limited>;

fn source(rows: i64, can: Capabilities) -> Source {
    DelayedSource::new(Limited { rows: MemorySource::new(table(rows)), can }, 0)
}

fn sorted(column: &str, direction: Direction) -> ViewQuery {
    ViewQuery { sort: vec![SortKey::new(column, direction)], ..ViewQuery::default() }
}

fn over_five() -> Filter {
    Filter::Is { column: ColumnId::new("n"), compare: Compare::Gt, value: Value::Int(5) }
}

type Hybrid = HybridSource<Source>;

fn ask(query: &ViewQuery, group_path: Vec<Value>, range: std::ops::Range<usize>) -> SourceRequest {
    SourceRequest::Fetch(Box::new(FetchRequest::new(
        query.clone(),
        group_path,
        PageRequest::Range(range),
    )))
}

/// Asks, and runs the source's clock until the answer is in.
fn answer(hybrid: &mut Hybrid, inner: &Source, id: u64, request: SourceRequest) -> SourceReply {
    hybrid.start(RequestId(id), request);
    for _ in 0..100 {
        inner.advance(1);
        if let Some((_, reply)) = hybrid.poll().into_iter().find(|(at, _)| at.0 == id) {
            return reply;
        }
    }
    unreachable!("no answer")
}

fn page(reply: SourceReply) -> Page {
    match reply {
        SourceReply::Page(Ok(page)) => page,
        other => unreachable!("{other:?}"),
    }
}

fn ns(page: &Page) -> Vec<Value> {
    (page.rows.iter())
        .map(|row| match row {
            PageRow::Data { values, .. } => values[1].clone(),
            PageRow::Group { key, .. } => key.clone(),
            _ => Value::Null,
        })
        .collect()
}

fn fetched(source: &Source) -> Vec<ViewQuery> {
    (source.started().into_iter())
        .filter_map(|(_, request)| match request {
            SourceRequest::Fetch(fetch) => Some(fetch.query),
            _ => None,
        })
        .collect()
}

#[test]
fn the_source_filters_and_the_engine_sorts_over_every_row() {
    let inner = source(30, filters_only());
    let mut hybrid = HybridSource::new(inner.clone(), HybridConfig::default().with_block(8));
    let query = ViewQuery { filter: Some(over_five()), ..sorted("n", Direction::Descending) };
    let got = page(answer(&mut hybrid, &inner, 1, ask(&query, Vec::new(), 0..3)));
    assert_eq!(got.count, Count::Exact(24));
    assert_eq!(ns(&got), vec![Value::Int(29), Value::Int(28), Value::Int(27)]);
    // The source was asked only the filter, in blocks, never the sort.
    let asked = fetched(&inner);
    assert_eq!(asked.len(), 3);
    assert!(asked.iter().all(|query| query.sort.is_empty() && query.filter.is_some()));
    assert_eq!(hybrid.readout().as_deref(), Some("source: filter; engine: sort"));
    // The next page comes from the rows loaded.
    let next = page(answer(&mut hybrid, &inner, 2, ask(&query, Vec::new(), 3..5)));
    assert_eq!(ns(&next), vec![Value::Int(26), Value::Int(25)]);
    assert_eq!(fetched(&inner).len(), 3);
}

#[test]
fn a_source_that_runs_it_all_is_asked_it_all() {
    let mut can = filters_only();
    can.sort = true;
    let inner = source(10, can);
    let mut hybrid = HybridSource::new(inner.clone(), HybridConfig::default());
    let query = sorted("n", Direction::Ascending);
    assert!(hybrid.split(&query).is_source_only());
    assert_eq!(hybrid.readout().as_deref(), Some("source: all"));
    let got = page(answer(&mut hybrid, &inner, 1, ask(&query, Vec::new(), 0..2)));
    assert_eq!(ns(&got), vec![Value::Int(0), Value::Int(1)]);
    assert!(fetched(&inner).iter().all(|asked| asked.same_as(&query)));
    assert_eq!(hybrid.loaded(), None);
}
#[test]
fn text_and_descending_sorts_go_to_the_engine_when_the_source_differs() {
    let mut can = filters_only();
    can.sort = true;
    let config = HybridConfig::default().with_sort(SortFidelity::plain());
    let mut hybrid = HybridSource::new(source(5, can), config);
    assert!(hybrid.split(&sorted("n", Direction::Ascending)).is_source_only());
    let text = hybrid.split(&sorted("name", Direction::Ascending));
    assert_eq!(text.engine, vec![EngineStage::Sort]);
    let down = hybrid.split(&sorted("n", Direction::Descending));
    assert_eq!(down.engine, vec![EngineStage::Sort]);
    assert_eq!(hybrid.readout().as_deref(), Some("source: rows; engine: sort"));
}

#[test]
fn the_split_follows_the_sources_capabilities() {
    let inner = source(5, filters_only());
    let mut hybrid = HybridSource::new(inner.clone(), HybridConfig::default());
    let query = sorted("n", Direction::Ascending);
    assert!(!hybrid.split(&query).is_source_only());
    inner.with(|limited| limited.can.sort = true);
    assert!(hybrid.split(&query).is_source_only());
}

#[test]
fn more_rows_than_the_limit_are_refused_with_a_reason() {
    let config = HybridConfig::default().with_max_rows(10).with_block(4);
    let inner = source(30, Capabilities::default());
    let mut hybrid = HybridSource::new(inner.clone(), config);
    let query = sorted("n", Direction::Ascending);
    let reply = answer(&mut hybrid, &inner, 1, ask(&query, Vec::new(), 0..5));
    let SourceReply::Page(Err(error)) = reply else { unreachable!("{reply:?}") };
    assert!(error.to_string().contains("more rows"), "{error}");
}

#[test]
fn the_engine_groups_once_every_row_is_in() {
    let inner = source(9, filters_only());
    let mut hybrid = HybridSource::new(inner.clone(), HybridConfig::default());
    let query = ViewQuery { group_by: vec![ColumnId::new("name")], ..ViewQuery::default() };
    let top = page(answer(&mut hybrid, &inner, 1, ask(&query, Vec::new(), 0..3)));
    assert_eq!(top.count, Count::Exact(3));
    assert_eq!(ns(&top), vec![Value::text("A"), Value::text("b"), Value::text("c")]);
    let inside = page(answer(&mut hybrid, &inner, 2, ask(&query, vec![Value::text("A")], 0..9)));
    assert_eq!(inside.count, Count::Exact(3));
}

#[test]
fn a_cell_set_keeps_the_loaded_rows_in_step() {
    let inner = source(6, filters_only());
    let mut hybrid = HybridSource::new(inner.clone(), HybridConfig::default());
    let query = sorted("n", Direction::Descending);
    let before = page(answer(&mut hybrid, &inner, 1, ask(&query, Vec::new(), 0..6)));
    let PageRow::Data { id, .. } = &before.rows[5] else { unreachable!() };
    let edit = Edit::SetCell { row: *id, column: ColumnId::new("n"), value: Value::Int(99) };
    let applied = answer(&mut hybrid, &inner, 2, SourceRequest::Apply(vec![edit]));
    assert!(matches!(applied, SourceReply::Applied(Ok(_))));
    let loads = fetched(&inner).len();
    let after = page(answer(&mut hybrid, &inner, 3, ask(&query, Vec::new(), 0..1)));
    assert_eq!(ns(&after), vec![Value::Int(99)]);
    assert_eq!(fetched(&inner).len(), loads, "answered from the rows loaded");
    assert_eq!(hybrid.loaded(), Some((6, true)));
}

#[test]
fn facets_and_finds_the_source_cannot_answer_come_from_the_loaded_rows() {
    let inner = source(6, filters_only());
    let mut hybrid = HybridSource::new(inner.clone(), HybridConfig::default());
    let facet = FacetRequest::new(ViewQuery::default(), ColumnId::new("name"), "", 100);
    let reply = answer(&mut hybrid, &inner, 1, SourceRequest::Facet(Box::new(facet)));
    let SourceReply::Facet(Ok(facet)) = reply else { unreachable!("{reply:?}") };
    assert_eq!(facet.values.len(), 3);
}
