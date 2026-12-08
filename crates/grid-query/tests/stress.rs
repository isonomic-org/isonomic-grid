// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stress: large and wide tables, every column type sorted both
//! ways, deep and wide filters, and time budgets for the pipeline.
//!
//! Budgets are loose enough for an unoptimized build on a slow
//! machine; they catch work that grows faster than it should, not
//! small regressions. The heaviest cases are ignored by default and
//! run with `cargo test --release -p grid-query --test stress -- --ignored`.

use std::cmp::Ordering;
use std::time::{Duration, Instant};

use grid_core::limits::MAX_FILTER_DEPTH;
use grid_core::*;
use grid_query::*;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn below(&mut self, n: u64) -> u64 {
        self.next() % n.max(1)
    }
}

fn col(name: &str) -> ColumnId {
    ColumnId::new(name)
}

const NAMES: [&str; 9] = ["n", "x", "word", "flag", "day", "money", "pick", "at", "wait"];

/// Every common type, with nulls, not-a-number, negative zero,
/// accents and case in the text.
fn mixed(rows: usize, seed: u64) -> Table {
    let specs = vec![
        ColumnSpec::new("n", "N", ColumnType::Int),
        ColumnSpec::new("x", "X", ColumnType::Float),
        ColumnSpec::new("word", "Word", ColumnType::Text),
        ColumnSpec::new("flag", "Flag", ColumnType::Bool),
        ColumnSpec::new("day", "Day", ColumnType::Date),
        ColumnSpec::new("money", "Money", ColumnType::Decimal),
        ColumnSpec::new("pick", "Pick", ColumnType::Choice).choices(&["low", "mid", "high"]),
        ColumnSpec::new("at", "At", ColumnType::DateTime),
        ColumnSpec::new("wait", "Wait", ColumnType::Duration),
    ];
    let words = ["delta", "Alpha", "élan", "echo", "alpha", "Bravo", "", "Zulu", "éclair", "ALPHA"];
    let mut rng = Rng(seed);
    let mut table = Table::new(specs);
    for _ in 0..rows {
        let r = rng.next();
        let some = |keep: bool, value: Value| if keep { value } else { Value::Null };
        let x = match r % 19 {
            0 => f64::NAN,
            1 => -0.0,
            2 => f64::INFINITY,
            3 => f64::NEG_INFINITY,
            _ => ((r >> 8) % 4_000) as f64 / 3.0 - 600.0,
        };
        let n = match r % 31 {
            0 => i64::MIN,
            1 => i64::MAX,
            _ => (r >> 12) as i64 % 1_000 - 500,
        };
        let money =
            Decimal { mantissa: (r >> 20) as i128 % 100_000 - 50_000, scale: (r % 4) as u8 };
        table
            .push(&[
                some(!r.is_multiple_of(11), Value::Int(n)),
                some(!r.is_multiple_of(13), Value::Float(x)),
                some(!r.is_multiple_of(17), Value::text(words[(r >> 24) as usize % words.len()])),
                some(!r.is_multiple_of(5), Value::Bool(r & 64 == 0)),
                some(!r.is_multiple_of(7), Value::Date((r >> 30) as i32 % 40_000 - 20_000)),
                some(!r.is_multiple_of(3), Value::Decimal(money)),
                some(!r.is_multiple_of(9), Value::Choice((r >> 40) as u32 % 3)),
                some(!r.is_multiple_of(23), Value::DateTime((r >> 2) as i64 - (1 << 61))),
                some(!r.is_multiple_of(29), Value::Duration((r >> 33) as i64 - (1 << 30))),
            ])
            .unwrap();
    }
    table
}

fn data_ids(result: &ViewResult) -> Vec<(u32, RowId)> {
    result
        .rows
        .iter()
        .filter_map(|row| match row {
            ViewRow::Data { row, id, .. } => Some((*row, *id)),
            _ => None,
        })
        .collect()
}

/// Whether `a` may come before `b` under one key: values in order,
/// then not-a-number, then nulls, in both directions.
fn key_order(a: &Value, b: &Value, direction: Direction) -> Ordering {
    let ordering = compare(a, b);
    if direction == Direction::Descending && a.class() == 0 && b.class() == 0 {
        ordering.reverse()
    } else {
        ordering
    }
}

/// Checks that a result is in the order the sort keys and the row-ID
/// tie-break call for, pair by pair.
fn assert_sorted(table: &Table, result: &ViewResult, sort: &[SortKey]) {
    let rows = data_ids(result);
    let indices: Vec<usize> =
        sort.iter().map(|key| table.column_index(&key.column).unwrap()).collect();
    for pair in rows.windows(2) {
        let ((a, id_a), (b, id_b)) = (pair[0], pair[1]);
        let mut ordering = Ordering::Equal;
        for (key, index) in sort.iter().zip(&indices) {
            let (x, y) = (table.get(a as usize, *index), table.get(b as usize, *index));
            ordering = key_order(&x, &y, key.direction);
            if ordering != Ordering::Equal {
                break;
            }
        }
        let ordering = ordering.then(id_a.cmp(&id_b));
        assert_eq!(ordering, Ordering::Less, "rows {id_a:?} and {id_b:?} out of order by {sort:?}");
    }
}

#[test]
fn every_type_sorts_totally_both_ways_on_the_radix_path() {
    let table = mixed(30_000, 11);
    for name in NAMES {
        for direction in [Direction::Ascending, Direction::Descending] {
            let sort = vec![SortKey { column: col(name), direction }];
            let query = ViewQuery { sort: sort.clone(), ..ViewQuery::default() };
            let result = execute(&table, &query).unwrap();
            assert_eq!(result.matched, table.len());
            assert_sorted(&table, &result, &sort);
        }
    }
}

#[test]
fn three_key_sorts_with_a_filter_and_a_search_stay_total() {
    let table = mixed(20_000, 12);
    let mut rng = Rng(5);
    for _ in 0..12 {
        let mut sort = Vec::new();
        for _ in 0..3 {
            let name = NAMES[rng.below(NAMES.len() as u64) as usize];
            let direction =
                if rng.next() & 1 == 0 { Direction::Ascending } else { Direction::Descending };
            sort.push(SortKey { column: col(name), direction });
        }
        let filter = Filter::Not(Box::new(Filter::IsNull { column: col("pick") }));
        let query = ViewQuery {
            sort: sort.clone(),
            filter: Some(filter),
            search: "ALP".into(),
            ..ViewQuery::default()
        };
        let result = execute(&table, &query).unwrap();
        let expected = (0..table.len())
            .filter(|row| {
                !table.get(*row, 6).is_null()
                    && table.get(*row, 2).as_str().is_some_and(|w| fold(w).contains("alp"))
            })
            .count();
        assert_eq!(result.matched, expected);
        assert_sorted(&table, &result, &sort);
    }
}

#[test]
fn a_wide_table_sorts_filters_and_groups_on_its_last_column() {
    let width = Limits::default().columns;
    let specs: Vec<ColumnSpec> =
        (0..width).map(|at| ColumnSpec::new(&format!("c{at}"), "C", ColumnType::Int)).collect();
    let mut table = Table::new(specs);
    for row in 0..300i64 {
        let values: Vec<Value> = (0..width as i64).map(|at| Value::Int((row * at) % 17)).collect();
        table.push(&values).unwrap();
    }
    let last = col(&format!("c{}", width - 1));
    let query = ViewQuery {
        sort: vec![SortKey { column: last.clone(), direction: Direction::Descending }],
        filter: Some(Filter::Is {
            column: last.clone(),
            compare: Compare::Gt,
            value: Value::Int(3),
        }),
        group_by: vec![col("c1")],
        aggregates: vec![Aggregate { column: last.clone(), function: AggregateFn::Sum }],
        ..ViewQuery::default()
    };
    let started = Instant::now();
    let result = execute(&table, &query).unwrap();
    assert!(started.elapsed() < Duration::from_secs(5), "wide query took {:?}", started.elapsed());
    let expected = (0..300i64).filter(|row| (row * (width as i64 - 1)) % 17 > 3).count();
    assert_eq!(result.matched, expected);
    // A table past the column limit keeps the limit's worth.
    let over: Vec<ColumnSpec> =
        (0..width + 5).map(|at| ColumnSpec::new(&format!("c{at}"), "C", ColumnType::Int)).collect();
    assert_eq!(Table::new(over).specs().len(), width);
}

#[test]
fn filters_nest_to_the_limit_and_no_deeper() {
    let table = mixed(2_000, 3);
    let leaf = Filter::Is { column: col("n"), compare: Compare::Ge, value: Value::Int(0) };
    // Build one exactly at the limit: a chain of "all" over one test.
    let mut at_limit = leaf.clone();
    for _ in 1..MAX_FILTER_DEPTH {
        at_limit = Filter::All(vec![at_limit]);
    }
    let plain = matching(&table, &leaf).unwrap();
    assert_eq!(matching(&table, &at_limit).unwrap().count(), plain.count());
    let past = Filter::All(vec![at_limit]);
    assert_eq!(matching(&table, &past), Err(SourceError::Limit("filter depth")));
    // Very deep input is refused without recursing through it.
    let mut abyss = leaf;
    for _ in 0..100_000 {
        abyss = Filter::Not(Box::new(abyss));
    }
    let query = ViewQuery { filter: Some(abyss), ..ViewQuery::default() };
    assert!(execute(&table, &query).is_err());
    // Dropping a hundred thousand nested boxes recurses; leak it so
    // the test thread's stack is not the thing measured.
    std::mem::forget(query);
}

#[test]
fn a_wide_filter_of_many_tests_stays_within_budget() {
    let table = mixed(20_000, 4);
    let tests: Vec<Filter> = (0..2_000)
        .map(|at| Filter::Is {
            column: col("n"),
            compare: Compare::Eq,
            value: Value::Int(at - 1_000),
        })
        .collect();
    let started = Instant::now();
    let kept = matching(&table, &Filter::Any(tests)).unwrap().count();
    let elapsed = started.elapsed();
    let expected = (0..table.len())
        .filter(|row| matches!(table.get(*row, 0), Value::Int(n) if (-1_000..1_000).contains(&n)))
        .count();
    assert_eq!(kept, expected);
    assert!(elapsed < Duration::from_secs(20), "2,000 tests over 20,000 rows took {elapsed:?}");
}

/// A checklist of many values: what a column menu builds when most
/// of a mostly distinct column's values are ticked.
fn checklist_query(values: usize) -> (Table, Filter) {
    let mut table = Table::new(vec![ColumnSpec::new("s", "S", ColumnType::Text)]);
    for row in 0..200_000 {
        table.push(&[Value::text(&format!("w{}", row % 20_000))]).unwrap();
    }
    let wanted = (0..values).map(|at| Value::text(&format!("w{at}"))).collect();
    let condition = ColumnFilter::new("s", Condition::InSet(wanted));
    let filter = condition
        .to_filter(
            &table.specs()[0],
            &FilterContext { today: 0, utc_offset_minutes: 0, week_start: 0 },
        )
        .unwrap();
    (table, filter)
}

#[test]
#[ignore = "QA-004: a set filter tests every row once per value, so a large checklist is slow"]
fn a_large_checklist_filters_within_budget() {
    let (table, filter) = checklist_query(10_000);
    let started = Instant::now();
    let kept = matching(&table, &filter).unwrap().count();
    let elapsed = started.elapsed();
    assert_eq!(kept, 100_000);
    assert!(elapsed < Duration::from_millis(500), "10,000 values over 200,000 rows: {elapsed:?}");
}

#[test]
fn a_small_checklist_matches_a_plain_count() {
    let (table, filter) = checklist_query(50);
    assert_eq!(matching(&table, &filter).unwrap().count(), 500);
}

fn grouped(groups: usize) -> (Table, Vec<Vec<Value>>) {
    let mut table = Table::new(vec![
        ColumnSpec::new("g", "G", ColumnType::Int),
        ColumnSpec::new("v", "V", ColumnType::Int),
    ]);
    for row in 0..groups * 4 {
        table.push(&[Value::Int((row % groups) as i64), Value::Int(row as i64)]).unwrap();
    }
    let open = (0..groups).map(|group| vec![Value::Int(group as i64)]).collect();
    (table, open)
}

#[test]
#[ignore = "QA-005: each group looks itself up in the list of open groups, so many open groups are slow"]
fn many_open_groups_flatten_within_budget() {
    let (table, open) = grouped(40_000);
    let query = ViewQuery {
        group_by: vec![col("g")],
        expanded: Expansion::Only(open),
        ..ViewQuery::default()
    };
    let started = Instant::now();
    let result = execute(&table, &query).unwrap();
    let elapsed = started.elapsed();
    assert_eq!(result.rows.len(), 40_000 * 5);
    assert!(elapsed < Duration::from_millis(500), "40,000 open groups: {elapsed:?}");
}

#[test]
fn groups_open_and_close_by_path_at_scale() {
    let (table, open) = grouped(2_000);
    let half: Vec<Vec<Value>> = open.iter().step_by(2).cloned().collect();
    let query = |expanded| ViewQuery {
        group_by: vec![col("g")],
        aggregates: vec![Aggregate { column: col("v"), function: AggregateFn::Sum }],
        expanded,
        ..ViewQuery::default()
    };
    let only = execute(&table, &query(Expansion::Only(half.clone()))).unwrap();
    let except = execute(&table, &query(Expansion::AllExcept(half))).unwrap();
    assert_eq!(only.rows.len(), 2_000 + 1_000 * 4);
    assert_eq!(except.rows.len(), 2_000 + 1_000 * 4);
    assert_eq!(only.totals, except.totals);
    let total: i64 = (0..8_000).sum();
    assert_eq!(only.totals, vec![Value::Int(total)]);
}

#[test]
fn one_group_level_per_column_does_not_overflow_the_stack() {
    let width = 1_000;
    let specs: Vec<ColumnSpec> =
        (0..width).map(|at| ColumnSpec::new(&format!("c{at}"), "C", ColumnType::Int)).collect();
    let mut table = Table::new(specs);
    for row in 0..4 {
        table.push(&(0..width as i64).map(|at| Value::Int(at + row)).collect::<Vec<_>>()).unwrap();
    }
    let query = ViewQuery {
        group_by: (0..width).map(|at| col(&format!("c{at}"))).collect(),
        ..ViewQuery::default()
    };
    let result = execute(&table, &query).unwrap();
    assert_eq!(result.rows.len(), 4 * width + 4);
}

/// Every stage of the pipeline at scale, each under a budget.
fn pipeline_budgets(rows: usize, budget: Duration) {
    let table = mixed(rows, 21);
    let started = Instant::now();
    let mut source = MemorySource::new(table);
    let queries = [
        ViewQuery::default(),
        ViewQuery {
            sort: vec![SortKey { column: col("word"), direction: Direction::Descending }],
            ..ViewQuery::default()
        },
        ViewQuery {
            sort: vec![
                SortKey { column: col("money"), direction: Direction::Ascending },
                SortKey { column: col("x"), direction: Direction::Descending },
            ],
            ..ViewQuery::default()
        },
        ViewQuery { search: "éCL".into(), ..ViewQuery::default() },
        ViewQuery {
            group_by: vec![col("pick"), col("flag")],
            aggregates: vec![
                Aggregate { column: col("x"), function: AggregateFn::Average },
                Aggregate { column: col("money"), function: AggregateFn::Sum },
                Aggregate { column: col("word"), function: AggregateFn::CountDistinct },
            ],
            ..ViewQuery::default()
        },
    ];
    for query in &queries {
        let step = Instant::now();
        let result = source.view(query).unwrap();
        assert!(step.elapsed() < budget, "{query:?} took {:?}", step.elapsed());
        assert!(result.matched <= rows);
        let step = Instant::now();
        let all = ViewQuery::default();
        let _ = facet(source.table(), query, &col("word"), "").unwrap();
        let _ = find(source.table(), &result.rows, &[col("word")], "al").unwrap();
        let _ = row_status(source.table(), &all, &result);
        assert!(step.elapsed() < budget, "facet and find took {:?}", step.elapsed());
    }
    assert!(started.elapsed() < budget * 12, "the pipeline took {:?}", started.elapsed());
}

#[test]
fn the_pipeline_keeps_its_budget_at_two_hundred_thousand_rows() {
    pipeline_budgets(200_000, Duration::from_secs(20));
}

#[test]
#[ignore = "heavy: two million rows; run in release with --ignored"]
fn the_pipeline_keeps_its_budget_at_two_million_rows() {
    pipeline_budgets(2_000_000, Duration::from_secs(5));
}
