// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Groups and aggregates over a paged source: group rows by path of
//! keys, each open group's rows windowed, and the same answers as the
//! local executor.

mod paged_common;

use grid_core::*;
use grid_query::*;
use paged_common::{LATENCY, config, settle};

fn col(id: &str) -> ColumnId {
    ColumnId::new(id)
}

/// Teams, a number with nulls and not-a-number, and a duration.
fn teams(rows: usize) -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("team", "Team", ColumnType::Text),
        ColumnSpec::new("x", "X", ColumnType::Float),
        ColumnSpec::new("took", "Took", ColumnType::Duration),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    let names = ["core", "apps", "Édition", "edition", ""];
    for index in 0..rows {
        let team = match index % 7 {
            6 => Value::Null,
            at => Value::text(names[at % names.len()]),
        };
        let x = match index % 5 {
            0 => Value::Null,
            1 => Value::Float(f64::NAN),
            at => Value::Float(at as f64 * 1.5),
        };
        let took = Value::Duration(index as i64 * 1_000_000);
        table.push(&[team, x, took, Value::Int(index as i64)]).unwrap();
    }
    table
}

fn all_aggregates() -> Vec<Aggregate> {
    use AggregateFn::*;
    let mut aggregates = Vec::new();
    for column in ["x", "took", "team"] {
        for function in [Count, CountValues, CountDistinct, Sum, Average, Min, Max] {
            aggregates.push(Aggregate { column: col(column), function });
        }
    }
    aggregates
}

/// Shows every row until nothing more arrives, and reads the view
/// back as the local executor gives it.
fn read(
    table: &Table,
    paged: &mut PagedRows,
    mut poll: impl FnMut(&mut PagedRows) -> Polled,
) -> Result<ViewResult, SourceError> {
    let groups = paged.query().group_by.len();
    for _ in 0..10_000 {
        paged.show(0..paged.row_count().max(1), 0);
        let polled = poll(paged);
        let quiet = polled.is_empty();
        if let Some(error) = polled.errors.into_iter().next() {
            return Err(error);
        }
        if !paged.is_loading() && quiet {
            break;
        }
    }
    let mut rows = Vec::new();
    for line in 0..paged.row_count() {
        if let Some(group) = paged.group(line) {
            let PagedGroup { depth, path, count, aggregates, open } = group;
            rows.push(ViewRow::Group { depth, path, count, aggregates, open });
        } else if let Some(row) = paged.row(line) {
            let at = table.row_of(row.id).unwrap() as u32;
            rows.push(ViewRow::Data { depth: groups, row: at, id: row.id });
        } else {
            panic!("line {line} of {} never loaded", paged.row_count());
        }
    }
    let matched = match &rows[..] {
        [] => 0,
        _ if groups == 0 => rows.len(),
        _ => rows
            .iter()
            .map(|row| match row {
                ViewRow::Group { depth: 0, count, .. } => *count,
                _ => 0,
            })
            .sum(),
    };
    Ok(ViewResult { rows, matched, totals: paged.totals().to_vec(), tree: Vec::new() })
}

fn immediate(table: &Table, query: &ViewQuery, block: usize) -> Result<ViewResult, SourceError> {
    let source = Immediate::new(MemorySource::new(table.clone()));
    let mut paged = PagedRows::new(Box::new(source), config(block));
    paged.set_query(query.clone())?;
    read(table, &mut paged, |paged| paged.poll(0))
}

#[test]
fn every_case_of_the_shared_semantics_holds_through_a_paged_source() {
    let failures = semantics::check(|table, query| immediate(table, query, 2));
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn grouped_pages_match_the_local_executor_row_for_row() {
    let table = teams(53);
    let opened = vec![
        vec![Value::text("core")],
        vec![Value::Null],
        vec![Value::text("apps"), Value::Float(3.0)],
    ];
    for expanded in [
        Expansion::All,
        Expansion::None,
        Expansion::Only(opened.clone()),
        Expansion::AllExcept(opened),
    ] {
        for group_by in [vec![col("team")], vec![col("team"), col("x")], vec![col("x")]] {
            let query = ViewQuery {
                group_by,
                aggregates: all_aggregates(),
                sort: vec![SortKey { column: col("n"), direction: Direction::Descending }],
                expanded: expanded.clone(),
                ..ViewQuery::default()
            };
            let mut local = execute(&table, &query).unwrap();
            local.matched = local
                .rows
                .iter()
                .map(|row| match row {
                    ViewRow::Group { depth: 0, count, .. } => *count,
                    _ => 0,
                })
                .sum();
            for block in [1, 3, 100] {
                let paged = immediate(&table, &query, block).unwrap();
                assert_eq!(format!("{:?}", paged.rows), format!("{:?}", local.rows), "{query:?}");
                assert_eq!(format!("{:?}", paged.totals), format!("{:?}", local.totals));
            }
        }
    }
}

#[test]
fn a_flat_query_gets_its_totals_from_the_source() {
    let table = teams(20);
    let query = ViewQuery { aggregates: all_aggregates(), ..ViewQuery::default() };
    let paged = immediate(&table, &query, 4).unwrap();
    let local = execute(&table, &query).unwrap();
    assert_eq!(format!("{:?}", paged.totals), format!("{:?}", local.totals));
    // Durations sum to a duration.
    assert_eq!(paged.totals[10], Value::Duration((0..20).sum::<i64>() * 1_000_000));
}

fn delayed(rows: usize, block: usize) -> (DelayedSource<MemorySource>, PagedRows) {
    let source = DelayedSource::new(MemorySource::new(teams(rows)), LATENCY);
    let paged = PagedRows::new(Box::new(source.clone()), config(block));
    (source, paged)
}

fn fetches(source: &DelayedSource<MemorySource>) -> Vec<(Vec<Value>, PageRequest)> {
    source
        .started()
        .into_iter()
        .filter_map(|(_, request)| match request {
            SourceRequest::Fetch(fetch) => Some((fetch.group_path, fetch.page)),
            _ => None,
        })
        .collect()
}

fn show(source: &DelayedSource<MemorySource>, paged: &mut PagedRows, rows: std::ops::Range<usize>) {
    paged.show(rows, source.now());
    settle(source, paged);
}

#[test]
fn opening_a_group_fetches_its_rows_by_path_in_windows_and_closing_drops_them() {
    let (source, mut paged) = delayed(70_000, 100);
    let by_team = ViewQuery {
        group_by: vec![col("team")],
        aggregates: vec![Aggregate { column: col("took"), function: AggregateFn::Sum }],
        expanded: Expansion::None,
        ..ViewQuery::default()
    };
    paged.set_query(by_team.clone()).unwrap();
    show(&source, &mut paged, 0..30);
    // Five teams and the empty key, every one closed.
    assert_eq!((paged.row_count(), paged.count()), (6, Count::Exact(6)));
    assert_eq!(fetches(&source), [(vec![], PageRequest::Range(0..100))]);
    let apps = paged.group(1).unwrap();
    assert_eq!(
        (apps.path.clone(), apps.count, apps.open),
        (vec![Value::text("apps")], 10_000, false)
    );
    assert!(paged.row(1).is_none() && paged.row_id(1).is_none());

    // Opened by its path: only that group's rows are asked for, a
    // window at a time.
    let open = ViewQuery { expanded: Expansion::Only(vec![apps.path.clone()]), ..by_team.clone() };
    paged.set_query(open.clone()).unwrap();
    assert_eq!(paged.group(1).unwrap().count, 10_000, "the group rows stay");
    show(&source, &mut paged, 0..30);
    let asked = fetches(&source);
    let window = [PageRequest::Range(0..100), PageRequest::Range(100..200)];
    assert_eq!(asked[1..], window.map(|page| (apps.path.clone(), page)));
    assert_eq!(paged.row_count(), 6 + 10_000);
    assert!(paged.group(1).unwrap().open);
    assert!(paged.row(2).is_some() && paged.row(5_000).is_none());
    show(&source, &mut paged, 5_000..5_030);
    let asked = fetches(&source);
    assert!(asked[3..].iter().all(|(path, page)| {
        *path == apps.path
            && matches!(page, PageRequest::Range(range) if range.start >= 4_800 && range.end <= 5_200)
    }), "{asked:?}");
    let row = paged.row(5_000).unwrap().clone();
    assert_eq!(row.values[0], Value::text("apps"));
    assert_eq!(paged.position_of(row.id), Some(5_000));

    // Closed again: its rows go, and the groups after it move up.
    paged.set_query(by_team.clone()).unwrap();
    assert_eq!((paged.row_count(), paged.cached_rows()), (6, 6));
    assert_eq!(paged.position_of(row.id), None);
    assert_eq!(source.waiting(), 0);
}

#[test]
fn an_open_group_stays_open_by_its_keys_when_rows_change() {
    let (source, mut paged) = delayed(40, 10);
    let apps = vec![Value::text("apps")];
    let query = ViewQuery {
        group_by: vec![col("team")],
        expanded: Expansion::Only(vec![apps.clone()]),
        ..ViewQuery::default()
    };
    paged.set_query(query).unwrap();
    show(&source, &mut paged, 0..60);
    let before = paged.row_count();
    let at = (0..before).find(|line| paged.group(*line).is_some_and(|group| group.open)).unwrap();
    assert_eq!(paged.group(at).unwrap().path, apps);
    // Someone adds a row to a group ahead of it: the open group moves
    // down and stays open.
    let core = vec![Value::text("core"), Value::Null, Value::Duration(0), Value::Int(-1)];
    source.with(|memory| memory.apply(&[Edit::insert(core)]).map(drop)).unwrap();
    show(&source, &mut paged, 0..60);
    let after =
        (0..paged.row_count()).find(|line| paged.group(*line).is_some_and(|group| group.open));
    assert_eq!(after.map(|line| paged.group(line).unwrap().path), Some(apps));
    assert_eq!(paged.count(), Count::Exact(before));
}

#[test]
fn a_source_that_does_not_group_is_refused_and_row_edits_wait_for_a_flat_view() {
    struct Flat(Immediate<MemorySource>);
    impl PagedSource for Flat {
        fn schema(&self) -> &[ColumnSpec] {
            self.0.schema()
        }
        fn capabilities(&self) -> Capabilities {
            Capabilities { group: false, aggregate: false, ..self.0.capabilities() }
        }
        fn start(&mut self, id: RequestId, request: SourceRequest) {
            self.0.start(id, request);
        }
        fn poll(&mut self) -> Vec<(RequestId, SourceReply)> {
            self.0.poll()
        }
    }
    let flat = Flat(Immediate::new(MemorySource::new(teams(5))));
    let mut paged = PagedRows::new(Box::new(flat), config(10));
    let grouped = ViewQuery { group_by: vec![col("team")], ..ViewQuery::default() };
    assert_eq!(paged.set_query(grouped.clone()), Err(SourceError::Unsupported("grouping")));
    let totals = ViewQuery { aggregates: all_aggregates(), ..ViewQuery::default() };
    assert_eq!(paged.set_query(totals), Err(SourceError::Unsupported("aggregates")));
    assert_eq!(paged.query(), &ViewQuery::default());

    let source = Immediate::new(MemorySource::new(teams(5)));
    let mut paged = PagedRows::new(Box::new(source), config(10));
    paged.set_query(grouped).unwrap();
    for _ in 0..3 {
        paged.show(0..10, 0);
        paged.poll(0);
    }
    let row = paged.row_id(1).unwrap();
    let edit = Edit::DeleteRow { row };
    assert!(matches!(paged.send(&[edit]), Err(SourceError::Refused(_))));
    assert!(matches!(paged.gather(0..3), Err(SourceError::Refused(_))));
}

#[test]
fn rows_of_the_wrong_kind_for_a_level_are_an_error_not_a_panic() {
    struct Odd(Vec<ColumnSpec>, Vec<(RequestId, SourceReply)>, bool);
    impl PagedSource for Odd {
        fn schema(&self) -> &[ColumnSpec] {
            &self.0
        }
        fn capabilities(&self) -> Capabilities {
            Capabilities { group: true, aggregate: true, ..Capabilities::default() }
        }
        fn start(&mut self, id: RequestId, request: SourceRequest) {
            let SourceRequest::Fetch(fetch) = request else { return };
            let data = PageRow::Data { id: RowId(1), values: Vec::new() };
            let group =
                PageRow::Group { key: Value::Int(1), count: usize::MAX, aggregates: Vec::new() };
            // Groups where data rows belong, or the other way round;
            // and counts past any table.
            let row = if fetch.group_path.is_empty() == self.2 { group } else { data };
            let page = Page {
                rows: vec![row],
                count: Count::Exact(usize::MAX),
                totals: Vec::new(),
                tree: Vec::new(),
            };
            self.1.push((id, SourceReply::Page(Ok(page))));
        }
        fn poll(&mut self) -> Vec<(RequestId, SourceReply)> {
            std::mem::take(&mut self.1)
        }
    }
    for right in [false, true] {
        let specs = vec![ColumnSpec::new("n", "N", ColumnType::Int)];
        let mut paged = PagedRows::new(Box::new(Odd(specs, Vec::new(), right)), config(5));
        paged.set_query(ViewQuery { group_by: vec![col("n")], ..ViewQuery::default() }).unwrap();
        for top in [0, 3, usize::MAX - 10] {
            paged.show(top..top.saturating_add(10), 0);
            let polled = paged.poll(0);
            if top == 0 || right {
                assert_eq!(polled.errors.is_empty(), right);
            }
            let _ = (paged.row_count(), paged.count(), paged.group(top), paged.row(top));
        }
    }
}

#[test]
fn rows_of_an_open_group_scrolled_past_go_within_the_budget() {
    let source = DelayedSource::new(MemorySource::new(teams(20_000)), LATENCY);
    let config = PagedConfig { max_rows: 600, ..config(100) };
    let mut paged = PagedRows::new(Box::new(source.clone()), config);
    paged.set_query(ViewQuery { group_by: vec![col("team")], ..ViewQuery::default() }).unwrap();
    show(&source, &mut paged, 0..30);
    for top in [1_000, 2_000, 3_000, 9_000, 15_000] {
        show(&source, &mut paged, top..top + 30);
        assert!(paged.row(top).is_some() || paged.group(top).is_some(), "{top}");
        // The budget, give or take the block that arrived last.
        assert!(paged.cached_rows() <= 600 + 100 + 6, "{}", paged.cached_rows());
    }
    assert_eq!(paged.count(), Count::Exact(20_000 + 6));
    assert!(!paged.is_loading());
}

#[test]
fn the_same_query_with_a_not_a_number_group_open_keeps_its_rows() {
    let (source, mut paged) = delayed(40, 10);
    let query = ViewQuery {
        group_by: vec![col("x")],
        expanded: Expansion::Only(vec![vec![Value::Float(f64::NAN)]]),
        ..ViewQuery::default()
    };
    paged.set_query(query.clone()).unwrap();
    show(&source, &mut paged, 0..60);
    let (rows, held, asked) = (paged.row_count(), paged.cached_rows(), source.started().len());
    let open = (0..rows).find_map(|line| paged.group(line).filter(|group| group.open));
    assert!(open.is_some_and(|group| group.path[0].same_key(&Value::Float(f64::NAN))));
    assert!(held > rows / 2, "{held} of {rows}");
    // A copy of the query asks nothing again and drops nothing.
    let version = paged.version();
    paged.set_query(query.clone()).unwrap();
    show(&source, &mut paged, 0..60);
    assert_eq!((paged.row_count(), paged.cached_rows()), (rows, held));
    assert_eq!((source.started().len(), paged.version()), (asked, version));
    assert!(query.same_as(&query.clone()) && query != query.clone());
}

#[test]
fn the_loaded_rows_of_a_grouped_view_are_its_data_rows() {
    let (source, mut paged) = delayed(14, 10);
    let query = ViewQuery { group_by: vec![col("team")], ..ViewQuery::default() };
    paged.set_query(query).unwrap();
    show(&source, &mut paged, 0..60);
    let loaded = paged.loaded_positions();
    assert_eq!(loaded.len(), 14);
    assert!(loaded.iter().all(|line| paged.row(*line).is_some()));
    assert!(loaded.windows(2).all(|pair| pair[0] < pair[1]));
}
