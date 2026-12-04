// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Facets, the newer aggregates and filters, and selection summaries.

use grid_core::*;
use grid_query::*;

fn col(name: &str) -> ColumnId {
    ColumnId::new(name)
}

/// Name, team, age and score.
type Row = (&'static str, Option<&'static str>, Option<i64>, Option<f64>);

fn table() -> Table {
    let specs = vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("team", "Team", ColumnType::Text),
        ColumnSpec::new("age", "Age", ColumnType::Int),
        ColumnSpec::new("score", "Score", ColumnType::Float),
    ];
    let mut table = Table::new(specs);
    let rows: [Row; 7] = [
        ("Ann", Some("core"), Some(30), Some(2.5)),
        ("Bo", Some("Côre"), Some(30), Some(f64::NAN)),
        ("Cy", Some("apps"), None, Some(1.0)),
        ("Di", None, Some(41), None),
        ("Ed", Some(""), Some(19), Some(-0.0)),
        ("Flo", Some("apps"), Some(30), Some(0.0)),
        ("Gus", Some("core"), Some(i64::MAX), Some(4.0)),
    ];
    for (name, team, age, score) in rows {
        let cell = |v: Option<Value>| v.unwrap_or(Value::Null);
        table
            .push(&[
                Value::text(name),
                cell(team.map(Value::text)),
                cell(age.map(Value::Int)),
                cell(score.map(Value::Float)),
            ])
            .unwrap();
    }
    table
}

fn is(column: &str, compare: Compare, value: Value) -> Filter {
    Filter::Is { column: col(column), compare, value }
}

fn names(table: &Table, filter: Filter) -> Vec<String> {
    let query = ViewQuery { filter: Some(filter), ..Default::default() };
    let result = execute(table, &query).unwrap();
    let name = |row: &ViewRow| match row {
        ViewRow::Data { row, .. } => table.get(*row as usize, 0).as_str().unwrap().to_owned(),
        ViewRow::Group { .. } => String::new(),
    };
    result.rows.iter().map(name).collect()
}

#[test]
fn ends_with_ignores_case_and_accents() {
    let table = table();
    assert_eq!(
        names(&table, is("team", Compare::EndsWith, Value::text("ORE"))),
        ["Ann", "Bo", "Gus"]
    );
    assert_eq!(names(&table, is("name", Compare::EndsWith, Value::text("lo"))), ["Flo"]);
    assert!(names(&table, is("name", Compare::EndsWith, Value::text("too long"))).is_empty());
}

#[test]
fn is_empty_matches_null_and_empty_text_but_is_null_only_null() {
    let table = table();
    assert_eq!(names(&table, Filter::IsEmpty { column: col("team") }), ["Di", "Ed"]);
    assert_eq!(names(&table, Filter::IsNull { column: col("team") }), ["Di"]);
    assert_eq!(names(&table, Filter::IsEmpty { column: col("age") }), ["Cy"]);
}

#[test]
fn filters_nested_past_the_limit_are_refused() {
    let table = table();
    let mut filter = is("age", Compare::Gt, Value::Int(0));
    for _ in 1..Filter::MAX_DEPTH {
        filter = Filter::Not(Box::new(filter));
    }
    assert_eq!(filter.depth(), Filter::MAX_DEPTH);
    assert!(matching(&table, &filter).is_ok());
    let deeper = Filter::All(vec![filter]);
    assert_eq!(matching(&table, &deeper), Err(SourceError::Limit("filter depth")));
    let query = ViewQuery { filter: Some(deeper), ..Default::default() };
    assert!(execute(&table, &query).is_err());
}

fn totals(table: &Table, column: &str, functions: &[AggregateFn]) -> Vec<Value> {
    let aggregates =
        functions.iter().map(|f| Aggregate { column: col(column), function: *f }).collect();
    let sort = vec![SortKey { column: col("name"), direction: Direction::Descending }];
    let query = ViewQuery { aggregates, sort, ..Default::default() };
    execute(table, &query).unwrap().totals
}

#[test]
fn distinct_first_and_last_skip_nulls_and_follow_the_view_order() {
    use AggregateFn::*;
    let table = table();
    // Distinct dictionary codes: core, Côre, apps, "" (null skipped).
    assert_eq!(totals(&table, "team", &[CountDistinct]), [Value::Int(4)]);
    // 30, 41, 19, MAX.
    assert_eq!(totals(&table, "age", &[CountDistinct]), [Value::Int(4)]);
    // 2.5, NaN, 1.0, zero (both signs), 4.0.
    assert_eq!(totals(&table, "score", &[CountDistinct]), [Value::Int(5)]);
    // Sorted by name descending: Gus, Flo, Ed, Di, Cy, Bo, Ann.
    assert_eq!(totals(&table, "team", &[First, Last]), [Value::text("core"), Value::text("core")]);
    assert_eq!(totals(&table, "age", &[First, Last]), [Value::Int(i64::MAX), Value::Int(30)]);
    let grouped = ViewQuery {
        group_by: vec![col("team")],
        aggregates: vec![Aggregate { column: col("name"), function: Last }],
        ..Default::default()
    };
    let result = execute(&table, &grouped).unwrap();
    let apps = result.rows.iter().find_map(|row| match row {
        ViewRow::Group { path, aggregates, .. } if path[0] == Value::text("apps") => {
            Some(aggregates.clone())
        }
        _ => None,
    });
    assert_eq!(apps, Some(vec![Value::text("Flo")]));
}

#[test]
fn facets_count_values_in_sort_order_with_nulls_apart() {
    let table = table();
    let facet = facet(&table, &ViewQuery::default(), &col("team")).unwrap();
    // Folded forms tie for the two spellings; bytes break the tie.
    let listed: Vec<(Value, usize)> =
        facet.values.iter().map(|v| (v.value.clone(), v.count)).collect();
    assert_eq!(
        listed,
        [
            (Value::text(""), 1),
            (Value::text("apps"), 2),
            (Value::text("Côre"), 1),
            (Value::text("core"), 2),
        ]
    );
    assert_eq!(facet.nulls, 1);
    assert!(!facet.truncated);
    let scores = facet_of(&table, "score", ViewQuery::default());
    assert_eq!(scores.range, Some((Value::Float(-0.0), Value::Float(4.0))));
    assert!(scores.values.last().unwrap().value.class() == 1, "not-a-number is listed last");
    assert_eq!(scores.values.iter().map(|v| v.count).sum::<usize>(), 6);
}

fn facet_of(table: &Table, column: &str, query: ViewQuery) -> Facet {
    facet(table, &query, &col(column)).unwrap()
}

#[test]
fn facets_ignore_their_own_column_filter_but_honor_the_others() {
    let table = table();
    let filter = Filter::All(vec![
        is("team", Compare::Eq, Value::text("core")),
        is("age", Compare::Le, Value::Int(30)),
    ]);
    let query = ViewQuery { filter: Some(filter), ..Default::default() };
    // The team menu counts every team among rows aged up to 30.
    let teams = facet_of(&table, "team", query.clone());
    let listed: Vec<&str> = teams.values.iter().map(|v| v.value.as_str().unwrap()).collect();
    assert_eq!(listed, ["", "apps", "Côre", "core"]);
    // The age menu counts only the core team.
    let ages = facet_of(&table, "age", query.clone());
    assert_eq!(ages.values.len(), 2);
    assert_eq!(ages.range, Some((Value::Int(30), Value::Int(i64::MAX))));
    // A search narrows every facet.
    let searched = ViewQuery { search: "flo".into(), ..query };
    let teams = facet_of(&table, "team", searched);
    assert_eq!(teams.values.len(), 1);
    assert!(facet(&table, &ViewQuery::default(), &col("missing")).is_err());
}

#[test]
fn facets_stop_listing_at_the_limit() {
    let mut table = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
    for n in 0..(MAX_FACET_VALUES as i64 + 5) {
        table.push(&[Value::Int(n)]).unwrap();
    }
    let facet = facet_of(&table, "n", ViewQuery::default());
    assert!(facet.truncated);
    assert_eq!(facet.values.len(), MAX_FACET_VALUES);
    assert_eq!(facet.range, Some((Value::Int(0), Value::Int(MAX_FACET_VALUES as i64 + 4))));
}

#[test]
fn summaries_count_every_cell_and_add_only_numbers() {
    let table = table();
    // Ages of Ann, Bo, Cy (null), Di; names of Ann and Bo; one cell
    // out of range.
    let cells = [(0, 2), (1, 2), (2, 2), (3, 2), (0, 0), (1, 0), (99, 2), (0, 9)];
    let summary = summarize(&table, cells);
    assert_eq!(summary.cells, 8);
    assert_eq!(summary.values, 5);
    assert_eq!(summary.numbers, 3);
    assert_eq!(summary.sum, Value::Int(101));
    assert_eq!(summary.min, Value::Int(30));
    assert_eq!(summary.max, Value::Int(41));
    assert_eq!(summary.average.as_f64().map(|v| (v * 3.0).round()), Some(101.0));
    // An integer sum that overflows becomes a float.
    let summary = summarize(&table, [(0, 2), (6, 2)]);
    assert!(matches!(summary.sum, Value::Float(_)));
    // Not-a-number is a value but not a number.
    let summary = summarize(&table, [(1, 3), (0, 3)]);
    assert_eq!((summary.values, summary.numbers), (2, 1));
    assert_eq!(summary.sum, Value::Float(2.5));
    let empty = summarize(&table, [(0, 0)]);
    assert_eq!((empty.sum, empty.average), (Value::Null, Value::Null));
}
