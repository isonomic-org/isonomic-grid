// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The shared semantics, run against the memory executor, the memory
//! source and its paged fetch, and against executors that break one
//! rule each, which the cases must catch.

use std::collections::HashSet;

use grid_core::*;
use grid_query::semantics::{Case, Expect, Topic, cases, check};
use grid_query::*;

#[test]
fn the_memory_executor_passes_every_case() {
    let failures = check(execute);
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn the_memory_source_passes_every_case() {
    let failures = check(|table, query| {
        let mut source = MemorySource::new(table.clone());
        source.view(query).map(|result| (*result).clone())
    });
    assert!(failures.is_empty(), "{failures:#?}");
}

/// Reads a level two rows at a time and puts the pages together.
fn paged(source: &mut MemorySource, query: &ViewQuery, path: &[Value]) -> Vec<PageRow> {
    let mut rows = Vec::new();
    loop {
        let request = FetchRequest {
            query: query.clone(),
            group_path: path.to_vec(),
            page: PageRequest::Range(rows.len()..rows.len() + 2),
        };
        let page = source.fetch(&request).unwrap();
        if page.rows.is_empty() {
            assert_eq!(page.count, Count::Exact(rows.len()));
            return rows;
        }
        rows.extend(page.rows);
    }
}

#[test]
fn paged_fetches_pass_every_case() {
    let failures = check(|table, query| {
        let mut source = MemorySource::new(table.clone());
        let whole = source.view(query)?;
        let mut rows = Vec::new();
        let data =
            |id: RowId, depth| ViewRow::Data { depth, row: table.row_of(id).unwrap() as u32, id };
        for row in paged(&mut source, query, &[]) {
            match row {
                PageRow::Data { id, .. } => rows.push(data(id, 0)),
                PageRow::Group { key, count, aggregates } => {
                    let path = vec![key];
                    let open = query.expanded.is_open(&path);
                    let children = if open { paged(&mut source, query, &path) } else { Vec::new() };
                    rows.push(ViewRow::Group { depth: 0, path, count, aggregates, open });
                    rows.extend(children.into_iter().filter_map(|child| match child {
                        PageRow::Data { id, .. } => Some(data(id, 1)),
                        PageRow::Group { .. } => None,
                    }));
                }
            }
        }
        Ok(ViewResult {
            rows,
            matched: whole.matched,
            totals: whole.totals.clone(),
            tree: Vec::new(),
        })
    });
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn every_rule_has_a_case_and_names_are_unique() {
    let cases = cases();
    for topic in Topic::ALL {
        assert!(cases.iter().any(|case| case.topic == topic), "no case for {topic:?}");
    }
    let names: HashSet<_> = cases.iter().map(|case| case.name).collect();
    assert_eq!(names.len(), cases.len());
    // Every table took every row it was given.
    for case in &cases {
        assert!(!case.table.is_empty(), "{}", case.name);
        if let Expect::Rows(positions) = &case.expect {
            assert!(positions.iter().all(|at| *at < case.table.len()), "{}", case.name);
        }
    }
}

fn topics_failed(run: impl Fn(&Case) -> Result<ViewResult, SourceError>) -> HashSet<Topic> {
    cases()
        .iter()
        .filter(|case| !matches!(run(case), Ok(result) if case.verdict(&result).is_none()))
        .map(|case| case.topic)
        .collect()
}

fn data(table: &Table, positions: impl IntoIterator<Item = usize>) -> Vec<ViewRow> {
    positions
        .into_iter()
        .map(|at| ViewRow::Data { depth: 0, row: at as u32, id: table.row_id(at).unwrap() })
        .collect()
}

/// An executor that sorts one column with a comparison of its own.
fn sorted_by(
    case: &Case,
    order: impl Fn(&Value, &Value) -> std::cmp::Ordering,
) -> Result<ViewResult, SourceError> {
    let mut result = execute(&case.table, &case.query)?;
    if case.query.group_by.is_empty() && case.query.sort.len() == 1 {
        let column = case.table.column_index(&case.query.sort[0].column).unwrap();
        let mut positions: Vec<usize> = result
            .rows
            .iter()
            .filter_map(|row| match row {
                ViewRow::Data { row, .. } => Some(*row as usize),
                ViewRow::Group { .. } => None,
            })
            .collect();
        positions.sort_by_key(|at| case.table.row_id(*at));
        positions.sort_by(|a, b| order(&case.table.get(*a, column), &case.table.get(*b, column)));
        if case.query.sort[0].direction == Direction::Descending {
            positions.reverse();
        }
        result.rows = data(&case.table, positions);
    }
    Ok(result)
}

#[test]
fn an_executor_that_breaks_a_rule_is_caught() {
    // Descending as the reverse of ascending: nulls come first, ties
    // run backwards.
    let failed = topics_failed(|case| sorted_by(case, compare));
    assert!(failed.contains(&Topic::NullsInSorting) && failed.contains(&Topic::Ties), "{failed:?}");

    // Numbers compared as floats.
    let failed = topics_failed(|case| {
        sorted_by(case, |a, b| match (a.as_f64(), b.as_f64()) {
            (Some(x), Some(y)) if a.class() == 0 && b.class() == 0 => x.total_cmp(&y),
            _ => compare(a, b),
        })
    });
    assert!(failed.contains(&Topic::Numbers), "{failed:?}");

    // Text and labels compared by bytes.
    let failed = topics_failed(|case| {
        let spec = &case.table.specs()[0];
        sorted_by(case, |a, b| match (a, b) {
            (Value::Text(x), Value::Text(y)) => x.cmp(y),
            (Value::Choice(x), Value::Choice(y)) => {
                spec.choices[*x as usize].cmp(&spec.choices[*y as usize])
            }
            _ => compare(a, b),
        })
    });
    assert!(
        failed.contains(&Topic::TextComparison) && failed.contains(&Topic::Choices),
        "{failed:?}"
    );

    // No filter and no search.
    let failed = topics_failed(|case| {
        let query = ViewQuery { filter: None, search: String::new(), ..case.query.clone() };
        execute(&case.table, &query)
    });
    for topic in [Topic::TextSearch, Topic::EmptyAndNull, Topic::DatesAndTimes, Topic::Aggregates] {
        assert!(failed.contains(&topic), "{topic:?} not in {failed:?}");
    }

    // Groups in the order their rows appear.
    let failed = topics_failed(|case| {
        let mut result = execute(&case.table, &case.query)?;
        if !case.query.group_by.is_empty() {
            result.rows.reverse();
        }
        Ok(result)
    });
    assert!(failed.contains(&Topic::GroupOrder), "{failed:?}");

    // Not-a-number treated as null: it trades places with the null.
    let failed = topics_failed(|case| {
        let mut result = execute(&case.table, &case.query)?;
        let nan = |row: &ViewRow| matches!(row, ViewRow::Data { row, .. } if case.table.get(*row as usize, 0).class() == 1);
        if let Some(at) = result.rows.iter().position(nan)
            && at + 1 < result.rows.len()
        {
            result.rows.swap(at, at + 1);
        }
        Ok(result)
    });
    assert!(failed.contains(&Topic::NotANumber), "{failed:?}");

    // An executor that refuses everything fails everything.
    assert_eq!(check(|_, _| Err(SourceError::Unsupported("queries"))).len(), cases().len());
}

#[test]
fn the_not_a_number_group_opens_closes_and_pages_like_any_other() {
    let mut table = Table::new(vec![ColumnSpec::new("v", "V", ColumnType::Float)]);
    for value in [Value::Float(f64::NAN), Value::Float(1.0), Value::Float(f64::NAN), Value::Null] {
        table.push(&[value]).unwrap();
    }
    let nan = vec![Value::Float(f64::NAN)];
    let grouped = |expanded| ViewQuery {
        group_by: vec![ColumnId::new("v")],
        expanded,
        ..ViewQuery::default()
    };
    let shown = |expanded| {
        let result = execute(&table, &grouped(expanded)).unwrap();
        let ids = result.rows.iter().filter_map(|row| match row {
            ViewRow::Data { id, .. } => Some(id.0),
            ViewRow::Group { .. } => None,
        });
        ids.collect::<Vec<_>>()
    };
    assert_eq!(shown(Expansion::Only(vec![nan.clone()])), [1, 3]);
    assert_eq!(shown(Expansion::AllExcept(vec![nan.clone()])), [2, 4]);
    assert_eq!(shown(Expansion::Only(vec![vec![Value::Null]])), [4]);

    let mut source = MemorySource::new(table.clone());
    let children = paged(&mut source, &grouped(Expansion::None), &nan);
    let ids: Vec<u64> = children
        .iter()
        .filter_map(|row| match row {
            PageRow::Data { id, .. } => Some(id.0),
            PageRow::Group { .. } => None,
        })
        .collect();
    assert_eq!(ids, [1, 3]);
}
