// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A pivot's rows ordered by one of its columns: the groups under each
//! parent by their figure there, nulls and not-a-number last, ties in
//! key order.

use grid_core::*;
use grid_query::*;

fn col(id: &str) -> ColumnId {
    ColumnId::new(id)
}

/// Region, city, year, an amount and a score.
fn sales() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("region", "Region", ColumnType::Text),
        ColumnSpec::new("city", "City", ColumnType::Text),
        ColumnSpec::new("year", "Year", ColumnType::Int),
        ColumnSpec::new("amount", "Amount", ColumnType::Int),
        ColumnSpec::new("score", "Score", ColumnType::Float),
    ]);
    let rows: [(&str, &str, i64, i64, Value); 7] = [
        ("a", "x", 2024, 1, Value::Float(1.0)),
        ("a", "y", 2025, 2, Value::Float(f64::NAN)),
        ("a", "w", 2024, 9, Value::Null),
        ("b", "z", 2024, 4, Value::Float(3.0)),
        ("a", "x", 2025, 8, Value::Float(2.0)),
        ("c", "v", 2025, 3, Value::Float(0.5)),
        ("d", "u", 2025, 3, Value::Float(0.25)),
    ];
    for (region, city, year, amount, score) in rows {
        let row =
            [Value::text(region), Value::text(city), Value::Int(year), Value::Int(amount), score];
        table.push(&row).unwrap();
    }
    table
}

fn spec(value: Aggregate, columns: Vec<PivotField>, order: Option<PivotOrder>) -> ViewQuery {
    let spec = PivotSpec {
        rows: vec![PivotField::new("region"), PivotField::new("city")],
        columns,
        values: vec![value],
        totals: PivotTotals::default(),
        row_order: order,
    };
    ViewQuery { pivot: Some(spec), ..ViewQuery::default() }
}

fn sum() -> Aggregate {
    Aggregate { column: col("amount"), function: AggregateFn::Sum }
}

fn by(path: Vec<Value>, direction: Direction) -> Option<PivotOrder> {
    Some(PivotOrder { column: PivotColumn { path, value: 0 }, direction })
}

/// Each row's innermost key, as text.
fn keys(result: &PivotResult) -> Vec<String> {
    (result.rows.iter())
        .map(|row| match row.path.last() {
            Some(Value::Text(text)) => text.to_string(),
            other => format!("{other:?}"),
        })
        .collect()
}

#[test]
fn groups_under_each_parent_follow_the_grand_total() {
    let table = sales();
    let years = vec![PivotField::new("year")];
    // Grand totals: a 20 (x 9, y 2, w 9), b 4, c 3, d 3.
    let down = pivot(&table, &spec(sum(), years.clone(), by(Vec::new(), Direction::Descending)));
    let down = down.unwrap();
    assert_eq!(keys(&down), ["a", "w", "x", "y", "b", "z", "c", "v", "d", "u"]);
    let up = pivot(&table, &spec(sum(), years.clone(), by(Vec::new(), Direction::Ascending)));
    // Ties keep key order either way: c before d, w before x.
    assert_eq!(keys(&up.unwrap()), ["c", "v", "d", "u", "b", "z", "a", "y", "w", "x"]);
    // Every row keeps its figures: the same rows, reordered.
    let plain = pivot(&table, &spec(sum(), years, None)).unwrap();
    for row in &down.rows {
        let same = plain.rows.iter().find(|r| Value::same_path(&r.path, &row.path)).unwrap();
        assert_eq!(same.cells, row.cells);
    }
}

#[test]
fn an_empty_figure_goes_last_either_way() {
    let table = sales();
    // In 2024: a 10, b 4, and none for c and d, which keep key order.
    let in_2024 = vec![Value::Int(2024)];
    let years = vec![PivotField::new("year")];
    let up = pivot(&table, &spec(sum(), years.clone(), by(in_2024.clone(), Direction::Ascending)));
    let roots = |result: &PivotResult| -> Vec<String> {
        let roots = result.rows.iter().filter(|row| row.depth == 0);
        roots.map(|row| format!("{:?}", row.path[0])).collect()
    };
    let up = up.unwrap();
    let down = pivot(&table, &spec(sum(), years, by(in_2024, Direction::Descending))).unwrap();
    let text = |key: &str| format!("{:?}", Value::text(key));
    assert_eq!(roots(&up), [text("b"), text("a"), text("c"), text("d")]);
    assert_eq!(roots(&down), [text("a"), text("b"), text("c"), text("d")]);
}

#[test]
fn a_figure_of_only_skipped_values_is_empty_and_goes_last() {
    let table = sales();
    let largest = Aggregate { column: col("score"), function: AggregateFn::Max };
    for direction in [Direction::Ascending, Direction::Descending] {
        let result = pivot(&table, &spec(largest.clone(), Vec::new(), by(Vec::new(), direction)));
        let result = result.unwrap();
        let under_a: Vec<String> = (result.rows.iter())
            .filter(|row| row.depth == 1 && row.path[0] == Value::text("a"))
            .map(|row| format!("{:?}", row.path[1]))
            .collect();
        let under_a: Vec<String> =
            under_a.iter().map(|key| key.replace("Text(\"", "").replace("\")", "")).collect();
        // x 2.0 is the only number under a; the largest of y (only
        // not-a-number) and of w (only null) skip them and are empty,
        // last in key order.
        assert_eq!(under_a, ["x", "w", "y"], "{direction:?}");
    }
}

#[test]
fn a_column_the_pivot_does_not_make_leaves_key_order() {
    let table = sales();
    let gone = by(vec![Value::Int(1999)], Direction::Descending);
    let ordered = pivot(&table, &spec(sum(), vec![PivotField::new("year")], gone)).unwrap();
    let plain = pivot(&table, &spec(sum(), vec![PivotField::new("year")], None)).unwrap();
    assert_eq!(keys(&ordered), keys(&plain));
    assert_eq!(keys(&plain), ["a", "w", "x", "y", "b", "z", "c", "v", "d", "u"]);
}

#[test]
fn the_smallest_text_is_not_a_figure_to_order_by() {
    let table = sales();
    let first = Aggregate { column: col("city"), function: AggregateFn::Min };
    let spec = PivotSpec {
        rows: vec![PivotField::new("region")],
        columns: Vec::new(),
        values: vec![first],
        totals: PivotTotals::default(),
        row_order: by(Vec::new(), Direction::Ascending),
    };
    let query = ViewQuery { pivot: Some(spec), ..ViewQuery::default() };
    assert_eq!(
        pivot(&table, &query).unwrap_err(),
        SourceError::Unsupported("ordering a pivot by a text figure")
    );
}

#[test]
fn an_order_reads_back_and_a_spec_without_one_still_reads() {
    let query = spec(sum(), Vec::new(), by(vec![Value::Int(2024)], Direction::Descending));
    let text = serde_json::to_string(&query).unwrap();
    let back: ViewQuery = serde_json::from_str(&text).unwrap();
    assert_eq!(back.pivot.unwrap().row_order, query.pivot.unwrap().row_order);
    let older = r#"{"rows":[{"column":"region","direction":"Ascending"}],"values":[{"column":"amount","function":"Sum"}]}"#;
    let spec: PivotSpec = serde_json::from_str(older).unwrap();
    assert_eq!(spec.row_order, None);
}

#[test]
fn the_largest_document_or_custom_value_is_not_a_figure_to_order_by_either() {
    for ty in [ColumnType::Json, ColumnType::Custom, ColumnType::Bytes, ColumnType::Text] {
        let schema = vec![ColumnSpec::new("doc", "Doc", ty)];
        let spec = PivotSpec {
            values: vec![Aggregate { column: col("doc"), function: AggregateFn::Max }],
            ..PivotSpec::default()
        };
        let column = PivotColumn { path: Vec::new(), value: 0 };
        assert!(!spec.can_order_by(&column, &schema), "{ty:?}");
        let counted = PivotSpec {
            values: vec![Aggregate { column: col("doc"), function: AggregateFn::CountValues }],
            ..PivotSpec::default()
        };
        assert!(counted.can_order_by(&column, &schema), "{ty:?}");
    }
}
