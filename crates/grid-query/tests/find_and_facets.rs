// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Facets for filter menus, find with next and previous, and the
//! status bar's summaries.

use std::ops::RangeInclusive;

use grid_core::limits::{MAX_FACET_VALUES, MAX_FIND_MATCHES};
use grid_core::*;
use grid_query::*;

fn col(name: &str) -> ColumnId {
    ColumnId::new(name)
}

fn is(column: &str, compare: Compare, value: Value) -> Filter {
    Filter::Is { column: col(column), compare, value }
}

/// Teams, cities, scores and amounts.
fn table() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("team", "Team", ColumnType::Text),
        ColumnSpec::new("city", "City", ColumnType::Choice).choices(&["Rabat", "Zürich", "Lisbon"]),
        ColumnSpec::new("score", "Score", ColumnType::Float),
        ColumnSpec::new("n", "N", ColumnType::Int),
        ColumnSpec::new("price", "Price", ColumnType::Decimal),
    ]);
    let price = |m: i128| Value::Decimal(Decimal { mantissa: m, scale: 2 });
    let rows = [
        [Value::text("core"), Value::Choice(0), Value::Float(2.0), Value::Int(1), price(150)],
        [Value::text("Core"), Value::Choice(1), Value::Float(f64::NAN), Value::Int(2), price(25)],
        [Value::text("ops"), Value::Choice(1), Value::Float(-1.0), Value::Null, Value::Null],
        [Value::Null, Value::Choice(2), Value::Float(2.0), Value::Int(3), price(1)],
        [Value::text("core"), Value::Null, Value::Null, Value::Int(4), price(-100)],
    ];
    for row in rows {
        table.push(&row).unwrap();
    }
    table
}

#[test]
fn a_facet_counts_values_in_sort_order_with_nulls_apart() {
    let t = table();
    let f = facet(&t, &ViewQuery::default(), &col("team"), "").unwrap();
    assert_eq!(
        f.values,
        [(Value::text("Core"), 1), (Value::text("core"), 2), (Value::text("ops"), 1)]
    );
    assert_eq!((f.nulls, f.distinct, f.rows, f.truncated), (1, 3, 5, false));
    assert_eq!((f.min.clone(), f.max.clone()), (Value::Null, Value::Null), "text has no range");
    let f = facet(&t, &ViewQuery::default(), &col("score"), "").unwrap();
    let values: Vec<(String, usize)> =
        f.values.iter().map(|(v, n)| (format!("{v:?}"), *n)).collect();
    assert_eq!(
        values,
        [("Float(-1.0)".into(), 1), ("Float(2.0)".into(), 2), ("Float(NaN)".into(), 1)]
    );
    assert_eq!(
        (f.min, f.max),
        (Value::Float(-1.0), Value::Float(2.0)),
        "the range leaves out not-a-number"
    );
    let f = facet(&t, &ViewQuery::default(), &col("price"), "").unwrap();
    assert_eq!(f.min, Value::Decimal(Decimal { mantissa: -100, scale: 2 }));
    assert_eq!(f.max, Value::Decimal(Decimal { mantissa: 150, scale: 2 }));
    let f = facet(&t, &ViewQuery::default(), &col("city"), "").unwrap();
    assert_eq!(f.values, [(Value::Choice(0), 1), (Value::Choice(1), 2), (Value::Choice(2), 1)]);
}

#[test]
fn a_facet_counts_against_the_other_columns_filters() {
    let t = table();
    let filter = Filter::All(vec![
        is("team", Compare::Eq, Value::text("core")),
        is("n", Compare::Ge, Value::Int(2)),
    ]);
    let query = ViewQuery { filter: Some(filter), ..ViewQuery::default() };
    // The team menu ignores the team condition but keeps n >= 2.
    let teams = facet(&t, &query, &col("team"), "").unwrap();
    assert_eq!(teams.values, [(Value::text("Core"), 1), (Value::text("core"), 1)]);
    assert_eq!((teams.nulls, teams.rows), (1, 3));
    // The n menu ignores n >= 2 but keeps team = core.
    let n = facet(&t, &query, &col("n"), "").unwrap();
    assert_eq!(n.values, [(Value::Int(1), 1), (Value::Int(4), 1)]);
    assert_eq!((n.min, n.max), (Value::Int(1), Value::Int(4)));
    // A part that mixes columns holds for every menu.
    let mixed = Filter::Any(vec![
        is("team", Compare::Eq, Value::text("ops")),
        is("n", Compare::Eq, Value::Int(1)),
    ]);
    let query = ViewQuery { filter: Some(mixed), ..ViewQuery::default() };
    assert_eq!(facet(&t, &query, &col("team"), "").unwrap().rows, 2);
    // The search holds for every menu too.
    let query = ViewQuery { search: "zurich".into(), ..ViewQuery::default() };
    assert_eq!(facet(&t, &query, &col("city"), "").unwrap().values, [(Value::Choice(1), 2)]);
}

#[test]
fn a_facet_takes_the_column_out_of_nested_all_parts_only() {
    let t = table();
    let mixed = Filter::Any(vec![
        is("team", Compare::Eq, Value::text("ops")),
        is("n", Compare::Le, Value::Int(3)),
    ]);
    let nested = Filter::All(vec![
        Filter::All(vec![
            is("team", Compare::Eq, Value::text("core")),
            is("n", Compare::Ge, Value::Int(2)),
        ]),
        mixed.clone(),
    ]);
    // The team test inside the inner "all" goes; the "any" over two
    // columns stays whole.
    assert_eq!(
        nested.without(&col("team")),
        Some(Filter::All(vec![
            Filter::All(vec![is("n", Compare::Ge, Value::Int(2))]),
            mixed.clone()
        ]))
    );
    let query = ViewQuery { filter: Some(nested), ..ViewQuery::default() };
    // n >= 2 and (ops or n <= 3) keeps rows 1 and 3: Core and a null.
    let teams = facet(&t, &query, &col("team"), "").unwrap();
    assert_eq!(teams.values, [(Value::text("Core"), 1)]);
    assert_eq!((teams.nulls, teams.rows), (1, 2));
    // Given the filter to count over, the query's own is not used;
    // its search still is.
    let all = facet_over(&t, &query, None, &col("team"), "").unwrap();
    assert_eq!(all.rows, 5);
    let only = facet_over(&t, &query, Some(&mixed), &col("team"), "").unwrap();
    assert_eq!(only.rows, 4, "ops, or n of 1, 2 or 3");
    let searched = ViewQuery { search: "zurich".into(), ..query };
    assert_eq!(facet_over(&t, &searched, None, &col("team"), "").unwrap().rows, 2);
}

#[test]
fn a_facet_needle_narrows_text_and_choices_only() {
    let t = table();
    let teams = facet(&t, &ViewQuery::default(), &col("team"), " CÖRE ").unwrap();
    assert_eq!(teams.values.len(), 2);
    assert_eq!(teams.distinct, 3, "distinct counts before the needle");
    let cities = facet(&t, &ViewQuery::default(), &col("city"), "zur").unwrap();
    assert_eq!(cities.values, [(Value::Choice(1), 2)]);
    let numbers = facet(&t, &ViewQuery::default(), &col("n"), "zzz").unwrap();
    assert_eq!(numbers.values.len(), 4, "numbers are not narrowed");
    assert!(matches!(
        facet(&t, &ViewQuery::default(), &col("nope"), ""),
        Err(SourceError::UnknownColumn)
    ));
}

#[test]
fn a_facet_stops_at_its_limit() {
    let mut t = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
    for n in 0..(MAX_FACET_VALUES as i64 + 5) {
        t.push(&[Value::Int(n)]).unwrap();
    }
    t.push(&[Value::Int(0)]).unwrap();
    let f = facet(&t, &ViewQuery::default(), &col("n"), "").unwrap();
    assert_eq!(f.values.len(), MAX_FACET_VALUES);
    assert!(f.truncated);
    assert_eq!(f.distinct, MAX_FACET_VALUES + 5);
    assert_eq!(f.values[0], (Value::Int(0), 2));
    assert_eq!(f.max, Value::Int(MAX_FACET_VALUES as i64 + 4), "the range covers every value");
}

#[test]
fn a_facet_of_an_empty_table() {
    let t = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
    let f = facet(&t, &ViewQuery::default(), &col("n"), "").unwrap();
    assert_eq!((f.values.len(), f.nulls, f.distinct, f.rows), (0, 0, 0, 0));
    assert_eq!(f.min, Value::Null);
}

fn shown(t: &Table, query: &ViewQuery) -> Vec<ViewRow> {
    execute(t, query).unwrap().rows
}

#[test]
fn find_lists_cells_in_reading_order() {
    let t = table();
    let query = ViewQuery {
        sort: vec![SortKey { column: col("n"), direction: Direction::Descending }],
        ..ViewQuery::default()
    };
    let rows = shown(&t, &query);
    let columns = [col("team"), col("city"), col("n")];
    let found = find(&t, &rows, &columns, "CORE").unwrap();
    let cells: Vec<(u64, &str, usize, usize)> =
        found.matches.iter().map(|m| (m.id.0, m.column.as_str(), m.row, m.column_at)).collect();
    // Descending by n: IDs 5 (n 4), 4, 2, 1, then 3 (null n).
    assert_eq!(cells, [(5, "team", 0, 0), (2, "team", 2, 0), (1, "team", 3, 0)]);
    let found = find(&t, &rows, &columns, "o").unwrap();
    let cells: Vec<(usize, usize)> = found.matches.iter().map(|m| (m.row, m.column_at)).collect();
    // Every team holds an o, and of the cities only "Lisbon"; numbers
    // are not searched.
    assert_eq!(cells, [(0, 0), (1, 1), (2, 0), (3, 0), (4, 0)]);
    assert!(
        find(&t, &rows, &columns, "  ").unwrap().matches.is_empty(),
        "an empty needle finds nothing"
    );
    assert!(find(&t, &rows, &columns, "zzz").unwrap().matches.is_empty());
    assert!(matches!(find(&t, &rows, &[col("nope")], "a"), Err(SourceError::UnknownColumn)));
}

#[test]
fn find_steps_forward_and_back_and_wraps() {
    let t = table();
    let rows = shown(&t, &ViewQuery::default());
    let found = find(&t, &rows, &[col("team"), col("city")], "core").unwrap();
    let at = |m: Option<&FindMatch>| m.map(|m| (m.row, m.column_at));
    assert_eq!(at(found.next(None)), Some((0, 0)));
    assert_eq!(at(found.next(Some((0, 0)))), Some((1, 0)));
    assert_eq!(at(found.next(Some((1, 1)))), Some((4, 0)), "from between matches");
    assert_eq!(at(found.next(Some((4, 0)))), Some((0, 0)), "past the last wraps to the first");
    assert_eq!(at(found.previous(None)), Some((4, 0)));
    assert_eq!(at(found.previous(Some((4, 0)))), Some((1, 0)));
    assert_eq!(
        at(found.previous(Some((0, 0)))),
        Some((4, 0)),
        "before the first wraps to the last"
    );
    assert_eq!(found.ordinal(RowId(2), &col("team")), Some(2));
    assert_eq!(found.ordinal(RowId(3), &col("team")), None);
    let none = Found::default();
    assert_eq!(none.next(Some((0, 0))), None);
    assert_eq!(none.previous(None), None);
}

#[test]
fn find_passes_over_group_rows_and_stops_at_its_limit() {
    let t = table();
    let grouped = ViewQuery { group_by: vec![col("team")], ..ViewQuery::default() };
    let rows = shown(&t, &grouped);
    let found = find(&t, &rows, &[col("team")], "core").unwrap();
    assert_eq!(found.matches.len(), 3, "only data rows match");
    assert!(found.matches.iter().all(|m| matches!(rows[m.row], ViewRow::Data { .. })));

    let mut big = Table::new(vec![ColumnSpec::new("t", "T", ColumnType::Text)]);
    for _ in 0..MAX_FIND_MATCHES + 3 {
        big.push(&[Value::text("x")]).unwrap();
    }
    let rows = shown(&big, &ViewQuery::default());
    let found = find(&big, &rows, &[col("t")], "x").unwrap();
    assert_eq!(found.matches.len(), MAX_FIND_MATCHES);
    assert!(found.truncated);
}

#[test]
fn a_summary_of_selected_cells() {
    let t = table();
    let rows = shown(&t, &ViewQuery::default());
    let columns = [col("team"), col("score"), col("n"), col("price")];
    // The n column, all rows: 1, 2, null, 3, 4.
    let s = summarize(&t, &rows, &columns, &[(0..=4, 2..=2)]).unwrap();
    assert_eq!((s.cells, s.values, s.numbers), (5, 4, 4));
    assert_eq!((s.sum, s.average), (Value::Int(10), Value::Float(2.5)));
    assert_eq!((s.min, s.max), (Value::Int(1), Value::Int(4)));
    // Overlapping blocks count each cell once.
    let twice = summarize(&t, &rows, &columns, &[(0..=2, 2..=2), (1..=4, 2..=2)]).unwrap();
    assert_eq!((twice.cells, twice.sum), (5, Value::Int(10)));
    // Decimals add exactly; with integers the sum is a decimal.
    let s = summarize(&t, &rows, &columns, &[(0..=4, 3..=3)]).unwrap();
    assert_eq!(s.sum, Value::Decimal(Decimal { mantissa: 76, scale: 2 }));
    let s = summarize(&t, &rows, &columns, &[(0..=0, 2..=3)]).unwrap();
    assert_eq!(s.sum, Value::Decimal(Decimal { mantissa: 250, scale: 2 }), "1 + 1.50");
    // Floats make the sum a float; not-a-number and text are values
    // but not numbers.
    let s = summarize(&t, &rows, &columns, &[(0..=4, 0..=1)]).unwrap();
    assert_eq!((s.cells, s.values, s.numbers), (10, 8, 3));
    assert_eq!(s.sum, Value::Float(3.0));
    assert_eq!((s.min, s.max), (Value::Float(-1.0), Value::Float(2.0)));
    // Text only: no figures.
    let s = summarize(&t, &rows, &columns, &[(0..=4, 0..=0)]).unwrap();
    assert_eq!((s.numbers, s.sum, s.average), (0, Value::Null, Value::Null));
}

#[test]
fn a_summary_cuts_blocks_to_the_view_and_skips_group_rows() {
    let t = table();
    let rows = shown(&t, &ViewQuery::default());
    let columns = [col("n")];
    let s = summarize(&t, &rows, &columns, &[(3..=usize::MAX, 0..=9)]).unwrap();
    assert_eq!((s.cells, s.sum), (2, Value::Int(7)));
    let s = summarize(&t, &rows, &columns, &[(9..=12, 0..=0), (RangeInclusive::new(2, 1), 0..=0)])
        .unwrap();
    assert_eq!(s.cells, 0, "a block past the end or turned around is empty");
    let s = summarize(&t, &rows, &columns, &[]).unwrap();
    assert_eq!(s.cells, 0);
    let grouped = ViewQuery { group_by: vec![col("team")], ..ViewQuery::default() };
    let rows = shown(&t, &grouped);
    let s = summarize(&t, &rows, &columns, &[(0..=rows.len(), 0..=0)]).unwrap();
    assert_eq!((s.cells, s.sum), (5, Value::Int(10)), "group rows are not cells");
    let big = [col("n")];
    let mut t = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
    t.push(&[Value::Int(i64::MAX)]).unwrap();
    t.push(&[Value::Int(i64::MAX)]).unwrap();
    let rows = shown(&t, &ViewQuery::default());
    let s = summarize(&t, &rows, &big, &[(0..=1, 0..=0)]).unwrap();
    assert_eq!(
        s.sum,
        Value::Decimal(Decimal { mantissa: 2 * i128::from(i64::MAX), scale: 0 }),
        "past i64, still exact"
    );
}

#[test]
fn the_row_status_says_what_narrows_the_rows() {
    let t = table();
    let plain = ViewQuery::default();
    let status = row_status(&t, &plain, &execute(&t, &plain).unwrap());
    assert_eq!((status.total, status.matched, status.filtered), (5, 5, false));
    let filter = Filter::All(vec![
        is("n", Compare::Ge, Value::Int(2)),
        Filter::Not(Box::new(is("team", Compare::Eq, Value::text("ops")))),
        is("n", Compare::Le, Value::Int(3)),
    ]);
    let query = ViewQuery { filter: Some(filter), ..ViewQuery::default() };
    let status = row_status(&t, &query, &execute(&t, &query).unwrap());
    assert_eq!((status.total, status.matched, status.filtered), (5, 2, true));
    assert_eq!(status.filtered_columns, [col("n"), col("team")]);
    let search = ViewQuery { search: "ops".into(), ..ViewQuery::default() };
    let status = row_status(&t, &search, &execute(&t, &search).unwrap());
    assert_eq!((status.matched, status.filtered), (1, true));
}

#[test]
fn a_summary_sums_the_numbers_the_aggregates_sum() {
    let specs = vec![
        ColumnSpec::new("d", "D", ColumnType::Duration),
        ColumnSpec::new("day", "Day", ColumnType::Date),
        ColumnSpec::new("yes", "Yes", ColumnType::Bool),
        ColumnSpec::new("pick", "Pick", ColumnType::Choice).choices(&["a", "b"]),
    ];
    let mut t = Table::new(specs);
    for (d, day) in [(1, 10), (2, 20)] {
        let row = [Value::Duration(d), Value::Date(day), Value::Bool(true), Value::Choice(1)];
        t.push(&row).unwrap();
    }
    t.push(&[Value::Null, Value::Null, Value::Null, Value::Null]).unwrap();
    let rows = shown(&t, &ViewQuery::default());
    let columns = [col("d"), col("day"), col("yes"), col("pick")];
    // Durations are numbers, summed as the column's sum is.
    let s = summarize(&t, &rows, &columns, &[(0..=2, 0..=0)]).unwrap();
    assert_eq!((s.cells, s.values, s.numbers), (3, 2, 2));
    assert_eq!(s.sum, aggregate(&t, 0, AggregateFn::Sum, &[0, 1, 2]));
    assert_eq!(s.average, aggregate(&t, 0, AggregateFn::Average, &[0, 1, 2]));
    assert_eq!((s.sum, s.average), (Value::Duration(3), Value::Duration(2)));
    assert_eq!((s.min, s.max), (Value::Duration(1), Value::Duration(2)));
    // Dates, booleans and choices are values but not numbers, as
    // their columns have no sum.
    let s = summarize(&t, &rows, &columns, &[(0..=2, 1..=3)]).unwrap();
    assert_eq!((s.cells, s.values, s.numbers), (9, 6, 0));
    assert_eq!((s.sum, s.average, s.min), (Value::Null, Value::Null, Value::Null));
    for column in 1..=3 {
        assert_eq!(aggregate(&t, column, AggregateFn::Sum, &[0, 1, 2]), Value::Null);
    }
}

#[test]
fn durations_and_plain_numbers_are_not_added_together() {
    let specs = vec![
        ColumnSpec::new("d", "D", ColumnType::Duration),
        ColumnSpec::new("e", "E", ColumnType::Duration),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ];
    let mut t = Table::new(specs);
    for (d, n) in [(1_000_000, 1), (2_000_000, 2)] {
        t.push(&[Value::Duration(d), Value::Duration(d * 3), Value::Int(n)]).unwrap();
    }
    let rows = shown(&t, &ViewQuery::default());
    let columns = [col("d"), col("e"), col("n")];
    // Two duration columns total as durations.
    let s = summarize(&t, &rows, &columns, &[(0..=1, 0..=1)]).unwrap();
    assert_eq!(s.numbers, 4);
    assert_eq!((s.sum, s.average), (Value::Duration(12_000_000), Value::Duration(3_000_000)));
    assert_eq!((s.min, s.max), (Value::Duration(1_000_000), Value::Duration(6_000_000)));
    // With integers there is no total, mean, least or greatest; the
    // counts stay.
    let s = summarize(&t, &rows, &columns, &[(0..=1, 0..=2)]).unwrap();
    assert_eq!((s.cells, s.values, s.numbers), (6, 6, 6));
    assert_eq!(
        [s.sum, s.average, s.min, s.max],
        [Value::Null, Value::Null, Value::Null, Value::Null]
    );
    // The integers alone are summed as before.
    let s = summarize(&t, &rows, &columns, &[(0..=1, 2..=2)]).unwrap();
    assert_eq!((s.sum, s.min), (Value::Int(3), Value::Int(1)));
}
