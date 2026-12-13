// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a window over a paged source asks besides the rows on screen:
//! a column's values for a filter menu, the next cell holding a text,
//! and every row of a span for a copy or an export, over rows that are
//! not loaded.

mod paged_common;

use grid_core::*;
use grid_query::semantics::check_lookups;
use grid_query::*;
use paged_common::*;

/// Every answer the polls took in.
fn answers(polls: Vec<Polled>) -> Vec<(RequestId, Answer)> {
    polls.into_iter().flat_map(|polled| polled.answers).collect()
}

/// The one answer to `id`.
fn answer(source: &Source, paged: &mut PagedRows, id: RequestId) -> Answer {
    let mut answers = answers(settle(source, paged));
    answers.extend(paged.poll(source.now()).answers);
    let mut theirs = answers.into_iter().filter(|(answer, _)| *answer == id);
    let first = theirs.next().map(|(_, answer)| answer).expect("an answer");
    assert!(theirs.next().is_none(), "answered once");
    first
}

fn rows_of(answer: Answer) -> Result<Vec<PagedRow>, SourceError> {
    match answer {
        Answer::Rows(rows) => rows,
        other => panic!("not rows: {other:?}"),
    }
}

fn n_of(row: &PagedRow) -> i64 {
    match row.values[1] {
        Value::Int(n) => n,
        _ => -1,
    }
}

#[test]
fn facets_and_finds_through_a_paged_source_follow_the_shared_semantics() {
    let through = |table: &Table| {
        let source = DelayedSource::new(MemorySource::new(table.clone()), LATENCY);
        let paged = PagedRows::new(Box::new(source.clone()), config(2));
        (source, paged)
    };
    let failures = check_lookups(
        |table, request| {
            let (source, mut paged) = through(table);
            let id = paged.ask_facet(request.clone())?;
            match answer(&source, &mut paged, id) {
                Answer::Facet(facet) => facet,
                other => panic!("not a facet: {other:?}"),
            }
        },
        |table, request| {
            let (source, mut paged) = through(table);
            let id = paged.ask_find(request.clone())?;
            match answer(&source, &mut paged, id) {
                Answer::Found(found) => found,
                other => panic!("not a find: {other:?}"),
            }
        },
    );
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn a_facet_counts_every_row_not_only_those_loaded() {
    let (source, mut paged) = open(10_000, config(100));
    show(&source, &mut paged, 0..30);
    let over =
        Filter::Is { column: ColumnId::new("n"), compare: Compare::Ge, value: Value::Int(9_990) };
    let query = ViewQuery { filter: Some(over), ..Default::default() };
    let request = FacetRequest::new(query, ColumnId::new("n"), "", 3);
    let id = paged.ask_facet(request).unwrap();
    assert!(paged.is_asking());
    let Answer::Facet(Ok(facet)) = answer(&source, &mut paged, id) else { panic!("no facet") };
    assert_eq!(facet.rows, 10);
    assert_eq!(facet.distinct, 10);
    assert_eq!(
        facet.values,
        vec![(Value::Int(9_990), 1), (Value::Int(9_991), 1), (Value::Int(9_992), 1)]
    );
    assert!(facet.truncated);
    assert!(!paged.is_asking());
}

#[test]
fn find_reaches_a_row_far_from_those_loaded() {
    let (source, mut paged) = open(10_000, config(100));
    show(&source, &mut paged, 0..30);
    let request = FindRequest::new(
        ViewQuery::default(),
        vec![ColumnId::new("name"), ColumnId::new("n")],
        "ROW 0900",
        Some((5, 0)),
        FindStep::Next,
    );
    let id = paged.ask_find(request.clone()).unwrap();
    let Answer::Found(Ok(found)) = answer(&source, &mut paged, id) else { panic!("no find") };
    let hit = found.hit.unwrap();
    // "row 09000" to "row 09009": ten cells, the first after row 5.
    assert_eq!((hit.row, hit.column_at, hit.column.as_str()), (9_000, 0, "name"));
    assert_eq!((found.ordinal, found.total), (Some(1), Some(10)));
    assert!(paged.row(9_000).is_none(), "found, not loaded");
    // Backward from there wraps to the last.
    let mut back = request.clone();
    back.from = Some((9_000, 0));
    back.step = FindStep::Previous;
    let id = paged.ask_find(back).unwrap();
    let Answer::Found(Ok(found)) = answer(&source, &mut paged, id) else { panic!("no find") };
    assert_eq!(found.hit.map(|hit| hit.row), Some(9_009));
    assert_eq!(found.ordinal, Some(10));
}

#[test]
fn a_source_that_does_not_list_or_find_is_refused_at_once() {
    struct Plain(DelayedSource<MemorySource>);
    impl PagedSource for Plain {
        fn schema(&self) -> &[ColumnSpec] {
            self.0.schema()
        }
        fn capabilities(&self) -> Capabilities {
            Capabilities { facet: false, find: false, ..self.0.capabilities() }
        }
        fn start(&mut self, id: RequestId, request: SourceRequest) {
            self.0.start(id, request)
        }
        fn poll(&mut self) -> Vec<(RequestId, SourceReply)> {
            self.0.poll()
        }
    }
    let source = DelayedSource::new(MemorySource::new(table(10)), LATENCY);
    let mut paged = PagedRows::new(Box::new(Plain(source.clone())), config(5));
    let facet = FacetRequest::new(ViewQuery::default(), ColumnId::new("n"), "", 10);
    assert!(matches!(paged.ask_facet(facet), Err(SourceError::Unsupported(_))));
    let find = FindRequest::new(
        ViewQuery::default(),
        vec![ColumnId::new("name")],
        "row",
        None,
        FindStep::Here,
    );
    assert!(matches!(paged.ask_find(find), Err(SourceError::Unsupported(_))));
    assert_eq!(source.waiting(), 0, "nothing was sent");
    // And a source asked anyway says it cannot.
    assert_eq!(
        DataSource::facet(
            &mut Plainly,
            &FacetRequest::new(ViewQuery::default(), ColumnId::new("n"), "", 1)
        ),
        Err(SourceError::Unsupported("facets"))
    );
}

/// A data source with none of the optional answers.
struct Plainly;
impl DataSource for Plainly {
    fn schema(&self) -> &[ColumnSpec] {
        &[]
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }
    fn fetch(&mut self, _: &FetchRequest) -> Result<Page, SourceError> {
        Err(SourceError::Unsupported("fetch"))
    }
    fn apply(&mut self, _: &[Edit]) -> Result<Vec<Change>, SourceError> {
        Err(SourceError::Unsupported("edits"))
    }
    fn changes(&mut self) -> Vec<Change> {
        Vec::new()
    }
}

#[test]
fn a_gather_brings_every_row_of_a_span_in_order_a_few_pages_at_a_time() {
    let (source, mut paged) = open(1_000, PagedConfig { max_fetches: 2, ..config(100) });
    show(&source, &mut paged, 0..30);
    let before = fetched(&source).len();
    let id = paged.gather(50..750).unwrap();
    assert_eq!(source.waiting(), 2, "two pages at a time");
    let rows = rows_of(answer(&source, &mut paged, id)).unwrap();
    assert_eq!(rows.len(), 700);
    assert!(rows.iter().enumerate().all(|(at, row)| n_of(row) == 50 + at as i64));
    assert_eq!(fetched(&source).len() - before, 7);
    // The window's own rows are not touched by it.
    assert_eq!(paged.cached_rows(), 200);
}

#[test]
fn a_gather_ends_where_the_rows_do() {
    let (source, mut paged) = open(250, config(100));
    source.hide_count(true);
    let id = paged.gather(0..1_000).unwrap();
    let rows = rows_of(answer(&source, &mut paged, id)).unwrap();
    assert_eq!(rows.len(), 250);
    let id = paged.gather(10..10).unwrap();
    assert_eq!(rows_of(answer(&source, &mut paged, id)), Ok(Vec::new()));
}

#[test]
fn a_gather_is_all_or_nothing() {
    let (source, mut paged) = open(1_000, config(100));
    let id = paged.gather(0..1_000).unwrap();
    source.advance(LATENCY);
    paged.poll(source.now());
    source.fail_fetches(Some("offline"));
    let outcome = rows_of(answer(&source, &mut paged, id));
    assert_eq!(outcome, Err(SourceError::Failed("offline".into())));
    // A new query, or rows that moved, fail it too.
    source.fail_fetches(None);
    let id = paged.gather(0..1_000).unwrap();
    let sort = vec![SortKey { column: ColumnId::new("n"), direction: Direction::Descending }];
    paged.set_query(ViewQuery { sort, ..Default::default() }).unwrap();
    assert!(rows_of(answer(&source, &mut paged, id)).is_err());
    let id = paged.gather(0..1_000).unwrap();
    paged.reload();
    assert!(rows_of(answer(&source, &mut paged, id)).is_err());
    assert!(!paged.is_asking());
}

#[test]
fn a_gather_past_its_budget_is_refused() {
    let (source, mut paged) = open(1_000, PagedConfig { max_gather_rows: 500, ..config(100) });
    assert_eq!(paged.gather(0..501), Err(SourceError::Limit("rows gathered at once")));
    assert_eq!(source.waiting(), 0);
    let (source, mut paged) = open(1_000, PagedConfig { max_bytes: 10_000, ..config(100) });
    let id = paged.gather(0..1_000).unwrap();
    let outcome = rows_of(answer(&source, &mut paged, id));
    assert_eq!(outcome, Err(SourceError::Limit("bytes gathered at once")));
    assert_eq!(source.waiting(), 0, "the rest was dropped");
}

#[test]
fn a_gather_shows_the_edits_that_wait() {
    let (source, mut paged) = open(1_000, config(100));
    show(&source, &mut paged, 0..30);
    let row = paged.row_id(3).unwrap();
    source.set_latency(10_000);
    paged.send(&[set_n(row, -3)]).unwrap();
    source.set_latency(LATENCY);
    let id = paged.gather(0..10).unwrap();
    for _ in 0..3 {
        source.advance(LATENCY);
        let polled = paged.poll(source.now());
        if let Some((_, answer)) = polled.answers.into_iter().find(|(answer, _)| *answer == id) {
            let rows = rows_of(answer).unwrap();
            assert_eq!(n_of(&rows[3]), -3);
            return;
        }
    }
    panic!("never gathered");
}

#[test]
fn a_gather_forgotten_is_cancelled() {
    let (source, mut paged) = open(1_000, config(100));
    let id = paged.gather(0..1_000).unwrap();
    paged.forget(id);
    assert!(!paged.is_asking());
    assert!(answers(settle(&source, &mut paged)).is_empty());
}

#[test]
fn the_lookup_cases_catch_wrong_answers() {
    use grid_query::semantics::lookup_cases;
    let nothing = Facet {
        values: Vec::new(),
        nulls: 0,
        distinct: 0,
        truncated: false,
        rows: 0,
        min: Value::Null,
        max: Value::Null,
    };
    let failures = check_lookups(|_, _| Ok(nothing.clone()), |_, _| Ok(FindReply::default()));
    // Only the find that has nothing to find gets it right.
    assert_eq!(failures.len(), lookup_cases().len() - 1, "{failures:#?}");
    let refused = check_lookups(
        |_, _| Err(SourceError::Unsupported("facets")),
        |_, _| Err(SourceError::Unsupported("find")),
    );
    assert_eq!(refused.len(), lookup_cases().len());
}

#[test]
fn a_named_function_goes_to_a_source_only_if_it_runs_it() {
    struct Runs(DelayedSource<MemorySource>);
    impl PagedSource for Runs {
        fn schema(&self) -> &[ColumnSpec] {
            self.0.schema()
        }
        fn capabilities(&self) -> Capabilities {
            self.0.capabilities()
        }
        fn start(&mut self, id: RequestId, request: SourceRequest) {
            self.0.start(id, request)
        }
        fn poll(&mut self) -> Vec<(RequestId, SourceReply)> {
            self.0.poll()
        }
        fn pushes_down(&self, name: &str) -> bool {
            name == "ge"
        }
    }
    let source = DelayedSource::new(MemorySource::new(table(10)), LATENCY);
    let paged = PagedRows::new(Box::new(Runs(source.clone())), config(5));
    let query = |name: &str| ViewQuery {
        filter: Some(Filter::named("n", name, vec![Value::Int(3)])),
        ..Default::default()
    };
    assert_eq!(paged.check(&query("ge")), Ok(()));
    assert_eq!(paged.check(&query("le")), Err(SourceError::UnknownFunction("le".into())));
    let plain = PagedRows::new(Box::new(source), config(5));
    assert!(plain.check(&query("ge")).is_err());
    let sum = ViewQuery { aggregates: vec![Aggregate::named("n", "sum")], ..Default::default() };
    assert_eq!(paged.check(&sum), Err(SourceError::UnknownFunction("sum".into())));
}
