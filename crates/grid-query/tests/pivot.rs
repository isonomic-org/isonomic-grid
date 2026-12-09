// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Pivots over a table: rows and columns headed by keys, every figure
//! the shared aggregate over the rows its drill-through query keeps.

use grid_core::*;
use grid_query::*;

fn col(id: &str) -> ColumnId {
    ColumnId::new(id)
}

/// Sales: region, year, an amount and a score, with null and
/// not-a-number keys, and text that differs only by case and accent.
fn sales() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("region", "Region", ColumnType::Text),
        ColumnSpec::new("year", "Year", ColumnType::Int),
        ColumnSpec::new("amount", "Amount", ColumnType::Int),
        ColumnSpec::new("score", "Score", ColumnType::Float),
    ]);
    let regions = [
        Value::text("north"),
        Value::text("South"),
        Value::text("south"),
        Value::text("Été"),
        Value::text("ete"),
        Value::Null,
    ];
    let scores = [Value::Float(1.5), Value::Float(f64::NAN), Value::Null, Value::Float(-0.0)];
    for at in 0..60i64 {
        let region = regions[at as usize % regions.len()].clone();
        let year = if at % 7 == 0 { Value::Null } else { Value::Int(2024 + at % 3) };
        let score = scores[at as usize % scores.len()].clone();
        table.push(&[region, year, Value::Int(at * 10), score]).unwrap();
    }
    table
}

fn sum(column: &str) -> Aggregate {
    Aggregate { column: col(column), function: AggregateFn::Sum }
}

fn spec(rows: &[&str], columns: &[&str], values: Vec<Aggregate>) -> PivotSpec {
    PivotSpec {
        rows: rows.iter().map(|id| PivotField::new(id)).collect(),
        columns: columns.iter().map(|id| PivotField::new(id)).collect(),
        values,
        totals: PivotTotals::default(),
        row_order: None,
    }
}

fn query(spec: PivotSpec) -> ViewQuery {
    ViewQuery { pivot: Some(spec), ..ViewQuery::default() }
}

#[test]
fn a_small_pivot_by_hand() {
    let mut table = Table::new(vec![
        ColumnSpec::new("region", "Region", ColumnType::Text),
        ColumnSpec::new("year", "Year", ColumnType::Int),
        ColumnSpec::new("amount", "Amount", ColumnType::Int),
    ]);
    for (region, year, amount) in [("b", 2024, 1), ("a", 2025, 2), ("a", 2024, 4), ("b", 2025, 8)] {
        table.push(&[Value::text(region), Value::Int(year), Value::Int(amount)]).unwrap();
    }
    let result = pivot(&table, &query(spec(&["region"], &["year"], vec![sum("amount")]))).unwrap();
    let paths: Vec<_> = result.columns.iter().map(|column| column.path.clone()).collect();
    assert_eq!(paths, [vec![Value::Int(2024)], vec![Value::Int(2025)], vec![]]);
    let rows: Vec<_> =
        result.rows.iter().map(|row| (row.path.clone(), row.cells.clone())).collect();
    assert_eq!(
        rows,
        [
            (vec![Value::text("a")], vec![Value::Int(4), Value::Int(2), Value::Int(6)]),
            (vec![Value::text("b")], vec![Value::Int(1), Value::Int(8), Value::Int(9)]),
        ]
    );
    assert_eq!(result.totals, [Value::Int(5), Value::Int(10), Value::Int(15)]);
    assert_eq!(result.matched, 4);
}

#[test]
fn every_figure_is_the_aggregate_of_its_drill_through_rows() {
    let table = sales();
    let values = vec![
        sum("amount"),
        Aggregate { column: col("score"), function: AggregateFn::Average },
        Aggregate { column: col("region"), function: AggregateFn::CountDistinct },
        Aggregate { column: col("amount"), function: AggregateFn::Count },
    ];
    let mut wide = spec(&["region"], &["year"], values.clone());
    wide.totals.column_subtotals = true;
    for spec in [wide, spec(&["year", "region"], &[], values.clone())] {
        let asked = query(spec);
        let result = pivot(&table, &asked).unwrap();
        let check = |row_path: &[Value], cells: &[Value]| {
            for (column, cell) in result.columns.iter().zip(cells) {
                let drill = asked.drill_through(row_path, &column.path).unwrap();
                let flat = ViewQuery { aggregates: vec![values[column.value].clone()], ..drill };
                let whole = execute(&table, &flat).unwrap();
                assert!(
                    whole.totals[0].same_key(cell),
                    "{row_path:?} {:?}: {cell:?} != {:?}",
                    column.path,
                    whole.totals[0]
                );
            }
        };
        for row in &result.rows {
            check(&row.path, &row.cells);
        }
        check(&[], &result.totals);
    }
}

#[test]
fn keys_go_as_the_column_sorts_with_nulls_last_either_way() {
    let table = sales();
    for direction in [Direction::Ascending, Direction::Descending] {
        let mut asked = spec(&["score"], &[], vec![sum("amount")]);
        asked.rows[0].direction = direction;
        let result = pivot(&table, &query(asked)).unwrap();
        let keys: Vec<Value> = result.rows.iter().map(|row| row.path[0].clone()).collect();
        let numbers = match direction {
            Direction::Ascending => [Value::Float(-0.0), Value::Float(1.5)],
            Direction::Descending => [Value::Float(1.5), Value::Float(-0.0)],
        };
        assert!(keys[0].same_key(&numbers[0]) && keys[1].same_key(&numbers[1]), "{keys:?}");
        assert!(keys[2].same_key(&Value::Float(f64::NAN)), "{keys:?}");
        assert_eq!(keys[3], Value::Null);
    }
}

#[test]
fn the_filter_and_search_come_first() {
    let table = sales();
    let filter = Filter::Is { column: col("year"), compare: Compare::Eq, value: Value::Int(2025) };
    let asked =
        ViewQuery { filter: Some(filter), ..query(spec(&["year"], &[], vec![sum("amount")])) };
    let result = pivot(&table, &asked).unwrap();
    assert_eq!(result.rows.len(), 1);
    assert_eq!(result.rows[0].path, [Value::Int(2025)]);
    assert_eq!(result.matched, result.rows[0].count);
}

#[test]
fn a_closed_row_group_hides_the_rows_under_it() {
    let table = sales();
    let open = query(spec(&["year", "region"], &[], vec![sum("amount")]));
    let all = pivot(&table, &open).unwrap();
    let first = all.rows[0].path.clone();
    let closed = ViewQuery { expanded: Expansion::AllExcept(vec![first.clone()]), ..open };
    let fewer = pivot(&table, &closed).unwrap();
    assert!(fewer.rows.len() < all.rows.len());
    assert!(!fewer.rows[0].open && fewer.rows[1].depth == 0);
    // The group's own figures do not change with it.
    assert_eq!(fewer.rows[0].cells, all.rows[0].cells);
}

#[test]
fn the_header_spans_columns_that_share_a_key() {
    let table = sales();
    let mut asked = spec(&[], &["year", "region"], vec![sum("amount")]);
    asked.totals.column_subtotals = true;
    let result = pivot(&table, &query(asked)).unwrap();
    assert_eq!(result.header_levels(), 2);
    let top = result.header(0);
    // Each year's columns, its subtotal among them, then the total.
    assert_eq!(top.last().map(|span| span.key.clone()), Some(None));
    let first = &top[0];
    let under: Vec<_> =
        result.columns[first.columns.clone()].iter().map(|c| c.path.len()).collect();
    assert_eq!(under.last(), Some(&1), "the subtotal closes its group: {under:?}");
    assert!(under[..under.len() - 1].iter().all(|length| *length == 2));
    assert_eq!(top.iter().map(|span| span.columns.len()).sum::<usize>(), result.columns.len());
}

#[test]
fn a_pivot_is_refused_with_the_reason() {
    let table = sales();
    let fine = query(spec(&["region"], &["year"], vec![sum("amount")]));
    let grouped = ViewQuery { group_by: vec![col("year")], ..fine.clone() };
    assert!(matches!(pivot(&table, &grouped), Err(SourceError::Unsupported(_))));
    let tree = ViewQuery { tree: Some(TreeSpec { parent: col("year") }), ..fine.clone() };
    assert!(matches!(pivot(&table, &tree), Err(SourceError::Unsupported(_))));
    let none = query(spec(&["region"], &[], Vec::new()));
    assert!(matches!(pivot(&table, &none), Err(SourceError::Refused(_))));
    let twice = query(spec(&["region"], &["region"], vec![sum("amount")]));
    assert!(matches!(pivot(&table, &twice), Err(SourceError::Refused(_))));
    let missing = query(spec(&["nowhere"], &[], vec![sum("amount")]));
    assert_eq!(pivot(&table, &missing), Err(SourceError::UnknownColumn));
    // A pivot is not a flat view.
    assert!(matches!(execute(&table, &fine), Err(SourceError::Unsupported(_))));
}

#[test]
fn too_many_columns_are_refused_not_cut() {
    let mut table = Table::new(vec![
        ColumnSpec::new("key", "Key", ColumnType::Int),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    for at in 0..(MAX_PIVOT_COLUMNS as i64 + 1) {
        table.push(&[Value::Int(at), Value::Int(1)]).unwrap();
    }
    let asked = query(spec(&[], &["key"], vec![sum("n")]));
    assert_eq!(pivot(&table, &asked), Err(SourceError::Limit("pivot columns")));
}

#[test]
fn an_empty_table_makes_an_empty_pivot() {
    let table = Table::new(vec![
        ColumnSpec::new("key", "Key", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    let result = pivot(&table, &query(spec(&["key"], &["key2"], vec![sum("n")])));
    assert_eq!(result, Err(SourceError::UnknownColumn));
    let result = pivot(&table, &query(spec(&["key"], &[], vec![sum("n")]))).unwrap();
    assert!(result.rows.is_empty());
    assert_eq!(result.matched, 0);
    assert_eq!(result.totals.len(), 1);
}

#[test]
fn a_columns_id_is_stable_and_a_spec_reads_back() {
    let table = sales();
    let asked = query(spec(&["region"], &["year"], vec![sum("amount")]));
    let once = pivot(&table, &asked).unwrap();
    let again = pivot(&table, &asked).unwrap();
    let ids = |result: &PivotResult| result.columns.iter().map(PivotColumn::id).collect::<Vec<_>>();
    assert_eq!(ids(&once), ids(&again));
    let mut unique = ids(&once);
    unique.sort_by(|a, b| a.as_str().cmp(b.as_str()));
    unique.dedup();
    assert_eq!(unique.len(), once.columns.len());
    let text = serde_json::to_string(&asked).unwrap();
    let back: ViewQuery = serde_json::from_str(&text).unwrap();
    assert!(back.same_as(&asked));
}

#[test]
fn figures_hold_with_two_fields_across_subtotals_and_float_keys() {
    let table = sales();
    let values =
        vec![sum("amount"), Aggregate { column: col("amount"), function: AggregateFn::Average }];
    let mut across = spec(&["score"], &["year", "region"], values.clone());
    across.totals.column_subtotals = true;
    let asked = query(across);
    let result = pivot(&table, &asked).unwrap();
    assert!(result.columns.iter().any(|column| column.path.len() == 1), "subtotals are there");
    for row in &result.rows {
        for (column, cell) in result.columns.iter().zip(&row.cells) {
            let drill = asked.drill_through(&row.path, &column.path).unwrap();
            let flat = ViewQuery { aggregates: vec![values[column.value].clone()], ..drill };
            let whole = execute(&table, &flat).unwrap();
            assert!(whole.totals[0].same_key(cell), "{:?} {:?}", row.path, column.path);
        }
    }
    // Negative zero and zero are one key, shown as zero, whichever
    // row comes first.
    let zero = result.rows.iter().find(|row| row.path[0].same_key(&Value::Float(0.0))).unwrap();
    assert_eq!(format!("{:?}", zero.path[0]), format!("{:?}", Value::Float(0.0)));
}

#[test]
fn many_groups_lay_out_in_time() {
    let mut table = Table::new(vec![
        ColumnSpec::new("id", "ID", ColumnType::Int),
        ColumnSpec::new("k", "K", ColumnType::Int),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    for at in 0..40_000i64 {
        table.push(&[Value::Int(at), Value::Int(at % 3), Value::Int(1)]).unwrap();
    }
    let rows = query(spec(&["id", "k"], &[], vec![sum("n")]));
    assert_eq!(pivot(&table, &rows).unwrap().rows.len(), 80_000);
    // Columns past the limit are refused before they are laid out.
    let columns = query(spec(&[], &["id", "k"], vec![sum("n")]));
    assert_eq!(pivot(&table, &columns), Err(SourceError::Limit("pivot columns")));
}
