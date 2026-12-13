// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rough timings for the query pipeline. Run with
//! `cargo run --release -p grid-query --example bench -- 1000000`.

use std::time::Instant;

use grid_core::*;
use grid_query::{
    Cancel, MemorySource, check, execute, execute_until, facet, find, pivot, summarize,
};

fn main() {
    let rows: usize = std::env::args().nth(1).and_then(|n| n.parse().ok()).unwrap_or(1_000_000);
    let specs = vec![
        ColumnSpec::new("id", "ID", ColumnType::Int),
        ColumnSpec::new("amount", "Amount", ColumnType::Float),
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("city", "City", ColumnType::Text),
        ColumnSpec::new("code", "Code", ColumnType::Text).comparator("backwards"),
    ];
    let cities = ["Rabat", "Tanger", "Toronto", "Miami", "Buffalo", "Lisbon", "Zürich", "Århus"];
    let mut state = 0x9E37_79B9_7F4A_7C15u64;
    let mut next = move || {
        state ^= state << 13;
        state ^= state >> 7;
        state ^= state << 17;
        state
    };
    let started = Instant::now();
    let mut table = Table::new(specs);
    // A comparator the keys cannot see through: text compared from its
    // last character back, so the rows are sorted by comparison.
    table.register_comparator("backwards", |a, b| {
        let (a, b) = (a.as_str().unwrap_or(""), b.as_str().unwrap_or(""));
        a.chars().rev().cmp(b.chars().rev())
    });
    for _ in 0..rows {
        let n = next();
        let row = [
            Value::Int((n % 1_000_000) as i64),
            Value::Float((n >> 20) as f64 / 1e6),
            Value::text(&format!("Customer {:07}", n % 5_000_000)),
            Value::text(cities[(n >> 40) as usize % cities.len()]),
            Value::text(&format!("{:07}", n % 3_000_000)),
        ];
        table.push(&row).expect("push");
    }
    println!("build {rows} rows: {:?}", started.elapsed());

    let col = ColumnId::new;
    let sort = |name: &str| SortKey { column: col(name), direction: Direction::Ascending };
    let is = |name: &str, compare, value| Filter::Is { column: col(name), compare, value };
    let cases: Vec<(&str, ViewQuery)> = vec![
        ("no query", ViewQuery::default()),
        ("sort by integer", ViewQuery { sort: vec![sort("id")], ..Default::default() }),
        (
            "sort by two keys",
            ViewQuery { sort: vec![sort("city"), sort("amount")], ..Default::default() },
        ),
        (
            "sort by text, mostly distinct",
            ViewQuery { sort: vec![sort("name")], ..Default::default() },
        ),
        (
            "sort with a comparator, mostly distinct",
            ViewQuery { sort: vec![sort("code")], ..Default::default() },
        ),
        (
            "sort with a comparator again, its ranks kept",
            ViewQuery { sort: vec![sort("code")], ..Default::default() },
        ),
        (
            "numeric filter",
            ViewQuery {
                filter: Some(is("id", Compare::Lt, Value::Int(1_000))),
                ..Default::default()
            },
        ),
        (
            "text contains",
            ViewQuery {
                filter: Some(is("name", Compare::Contains, Value::text("0042"))),
                ..Default::default()
            },
        ),
        (
            "checklist of 10,000 names",
            ViewQuery {
                filter: Some(Filter::OneOf {
                    column: col("name"),
                    values: (0..10_000).map(|n| Value::text(&format!("Customer {n:07}"))).collect(),
                }),
                ..Default::default()
            },
        ),
        (
            "checklist of 10,000 integers",
            ViewQuery {
                filter: Some(Filter::OneOf {
                    column: col("id"),
                    values: (0..10_000).map(Value::Int).collect(),
                }),
                ..Default::default()
            },
        ),
        ("search all columns", ViewQuery { search: "zurich".into(), ..Default::default() }),
        (
            "search two words",
            ViewQuery {
                search: "zurich 4".into(),
                search_options: SearchOptions::default().words(true),
                ..Default::default()
            },
        ),
        (
            "search whole words, exact case",
            ViewQuery {
                search: "Zurich".into(),
                search_options: SearchOptions::default().whole_words(true).exact_case(true),
                ..Default::default()
            },
        ),
        (
            "search a regular expression",
            ViewQuery {
                search: "^zu.*h$".into(),
                search_options: SearchOptions::default().regex(true),
                ..Default::default()
            },
        ),
        (
            "group by city, sum and average, collapsed",
            ViewQuery {
                group_by: vec![col("city")],
                aggregates: vec![
                    Aggregate { column: col("amount"), function: AggregateFn::Sum },
                    Aggregate { column: col("amount"), function: AggregateFn::Average },
                ],
                expanded: Expansion::None,
                ..Default::default()
            },
        ),
    ];
    for (label, query) in cases {
        let started = Instant::now();
        let result = execute(&table, &query).expect("query");
        println!(
            "{label}: {:?} ({} rows shown, {} matched)",
            started.elapsed(),
            result.rows.len(),
            result.matched
        );
    }

    // What a grid runs for a big table's query off the window's thread:
    // the check made at once, the run that can be stopped, and a run
    // stopped before it starts.
    let by_name = ViewQuery { sort: vec![sort("name")], ..Default::default() };
    let started = Instant::now();
    check(&table, &by_name).expect("check");
    println!("check a query without running it: {:?}", started.elapsed());
    // The text's ranks are known by now, so both sorts here are later
    // sorts of the same column.
    let started = Instant::now();
    let result = execute(&table, &by_name).expect("query");
    println!("sort by text again: {:?} ({} rows shown)", started.elapsed(), result.rows.len());
    let started = Instant::now();
    let result =
        execute_until(&table, &by_name, &Cancel::new()).expect("query").expect("not stopped");
    println!("the same, stoppable: {:?} ({} rows shown)", started.elapsed(), result.rows.len());
    let stopped = Cancel::new();
    stopped.cancel();
    let started = Instant::now();
    let none = execute_until(&table, &by_name, &stopped).expect("query");
    println!("sort by text, stopped: {:?} ({} results)", started.elapsed(), none.iter().count());

    // The same names in natural order: digit runs as numbers. The first
    // sort ranks the words in natural order; the next reuses the ranks.
    let mut natural =
        Table::new(vec![ColumnSpec::new("name", "Name", ColumnType::Text).natural_order()]);
    for row in 0..table.len() {
        natural.push(&[table.get(row, 2)]).expect("push");
    }
    for label in ["sort by text in natural order", "sort by text in natural order again"] {
        let started = Instant::now();
        let result = execute(&natural, &by_name).expect("query");
        println!("{label}: {:?} ({} rows shown)", started.elapsed(), result.rows.len());
    }

    // A pivot: city down the side, the thousands of the ID across the
    // top (ten columns), the sum of the amount.
    let mut decade = Table::new(vec![
        ColumnSpec::new("city", "City", ColumnType::Text),
        ColumnSpec::new("band", "Band", ColumnType::Int),
        ColumnSpec::new("amount", "Amount", ColumnType::Float),
    ]);
    for row in 0..table.len() {
        let band = match table.get(row, 0) {
            Value::Int(id) => Value::Int(id / 100_000),
            other => other,
        };
        decade.push(&[table.get(row, 3), band, table.get(row, 1)]).expect("push");
    }
    let spec = PivotSpec {
        rows: vec![PivotField::new("city")],
        columns: vec![PivotField::new("band")],
        values: vec![Aggregate { column: col("amount"), function: AggregateFn::Sum }],
        totals: PivotTotals::default(),
        row_order: None,
    };
    let asked = ViewQuery { pivot: Some(spec), ..Default::default() };
    let started = Instant::now();
    let laid = pivot(&decade, &asked).expect("pivot");
    println!(
        "pivot, one field each way: {:?} ({} rows, {} columns)",
        started.elapsed(),
        laid.rows.len(),
        laid.columns.len()
    );
    // The same pivot, its rows ordered by the grand total, largest first.
    let mut ordered = asked.clone();
    if let Some(spec) = ordered.pivot.as_mut() {
        let grand = PivotColumn::new(Vec::new(), 0);
        spec.row_order = Some(PivotOrder::new(grand, Direction::Descending));
    }
    let started = Instant::now();
    let laid = pivot(&decade, &ordered).expect("pivot");
    println!("pivot, rows ordered by a figure: {:?} ({} rows)", started.elapsed(), laid.rows.len());

    let filtered = ViewQuery {
        filter: Some(Filter::All(vec![
            is("city", Compare::Eq, Value::text("Rabat")),
            is("id", Compare::Lt, Value::Int(500_000)),
        ])),
        ..Default::default()
    };
    let started = Instant::now();
    let cities = facet(&table, &filtered, &col("city"), "").expect("facet");
    println!(
        "facet of text against another filter: {:?} ({} values)",
        started.elapsed(),
        cities.values.len()
    );
    let started = Instant::now();
    let ids = facet(&table, &ViewQuery::default(), &col("id"), "").expect("facet");
    println!(
        "facet of integers, mostly distinct: {:?} ({} values)",
        started.elapsed(),
        ids.values.len()
    );
    let shown = execute(&table, &ViewQuery::default()).expect("query").rows;
    let started = Instant::now();
    let found = find(&table, &shown, &[col("name"), col("city")], "zurich").expect("find");
    println!("find in two text columns: {:?} ({} cells)", started.elapsed(), found.matches.len());
    let started = Instant::now();
    let summary = summarize(&table, &shown, &[col("amount")], &[(0..=rows, 0..=0)]).expect("sum");
    println!("summary of a whole column: {:?} ({} cells)", started.elapsed(), summary.cells);

    // Row edits: each batch lays the columns out once.
    if rows < 2 {
        return;
    }
    let mut source = MemorySource::new(table);
    let ids = source.table().row_ids().to_vec();
    let started = Instant::now();
    for row in ids.iter().skip(1).step_by(1_000) {
        source.apply(&[Edit::DeleteRow { row: *row }]).expect("delete");
    }
    println!("delete 1,000 rows one batch each: {:?}", started.elapsed());
    // An edit while a query elsewhere holds the table copies it first.
    let held = source.snapshot();
    let mut timed = |label: &str, edits: Vec<Edit>| {
        let started = Instant::now();
        let changes = source.apply(&edits).expect("row edits");
        println!("{label}: {:?} ({} changes)", started.elapsed(), changes.len());
        changes
    };
    timed(
        "edit a cell while a query holds the table",
        vec![Edit::SetCell { row: ids[0], column: col("amount"), value: Value::Float(1.0) }],
    );
    drop(held);
    let one = timed("delete one row", vec![Edit::DeleteRow { row: ids[rows / 2] }]);
    timed("undo it, in place", Change::undo_all(&one));
    let many: Vec<Edit> =
        ids.iter().step_by(100).map(|row| Edit::DeleteRow { row: *row }).collect();
    let deleted = timed("delete every hundredth row", many);
    timed("undo it, in place", Change::undo_all(&deleted));
    timed(
        "move a row to the top",
        vec![Edit::MoveRow { row: ids[rows - 1], before: Some(ids[0]) }],
    );
    timed(
        "insert a row in the middle",
        vec![Edit::InsertRow { values: vec![], before: Some(ids[rows / 2]) }],
    );
    // The source's stage caches: a new sort keeps the filter's rows,
    // and an edit to a column no stage reads keeps the order.
    let filtered = ViewQuery {
        filter: Some(is("city", Compare::Ne, Value::text("Rabat"))),
        sort: vec![sort("amount")],
        ..Default::default()
    };
    let view = |source: &mut MemorySource, label: &str, query: &ViewQuery| {
        let started = Instant::now();
        let result = source.view(query).expect("view");
        println!("{label}: {:?} ({} rows shown)", started.elapsed(), result.rows.len());
    };
    view(&mut source, "source: filter and sort", &filtered);
    let mut by_id = filtered.clone();
    by_id.sort = vec![sort("id")];
    view(&mut source, "source: a new sort, the filter kept", &by_id);
    let edit = Edit::SetCell { row: ids[2], column: col("name"), value: Value::text("x") };
    source.apply(&[edit]).expect("edit");
    view(&mut source, "source: after an edit no stage reads", &by_id);
    let edit = Edit::SetCell { row: ids[2], column: col("id"), value: Value::Int(5) };
    source.apply(&[edit]).expect("edit");
    view(&mut source, "source: after an edit to the sorted column", &by_id);
    println!("source stage runs: {:?}", source.stage_runs());
}
