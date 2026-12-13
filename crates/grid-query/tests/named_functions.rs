// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Filters and aggregations registered by name.

use grid_core::*;
use grid_query::*;

fn table() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
        ColumnSpec::new("x", "X", ColumnType::Float),
    ]);
    let rows: [(&str, Option<i64>, Option<f64>); 7] = [
        ("Zoë", Some(1), Some(2.5)),
        ("ada", Some(3), Some(f64::NAN)),
        ("Bo", Some(2), None),
        ("", None, Some(-1.0)),
        ("zoe", Some(-4), Some(7.0)),
        ("Ćy", Some(3), Some(0.0)),
        ("ada", Some(9), Some(2.5)),
    ];
    for (name, n, x) in rows {
        let n = n.map_or(Value::Null, Value::Int);
        let x = x.map_or(Value::Null, Value::Float);
        table.push(&[Value::text(name), n, x]).ok();
    }
    table
}

fn kept(table: &Table, filter: Filter) -> Result<Vec<RowId>, SourceError> {
    let query = ViewQuery { filter: Some(filter), ..Default::default() };
    let result = execute(table, &query)?;
    Ok(result
        .rows
        .iter()
        .filter_map(|row| match row {
            ViewRow::Data { id, .. } => Some(*id),
            _ => None,
        })
        .collect())
}

fn total(table: &Table, aggregate: Aggregate) -> Result<Value, SourceError> {
    let query = ViewQuery { aggregates: vec![aggregate], ..Default::default() };
    Ok(execute(table, &query)?.totals.first().cloned().unwrap_or(Value::Null))
}

fn median(values: &[Value]) -> Value {
    let mut numbers: Vec<f64> = values.iter().filter_map(Value::as_f64).collect();
    numbers.sort_by(f64::total_cmp);
    match numbers.len() {
        0 => Value::Null,
        n if n % 2 == 1 => Value::Float(numbers[n / 2]),
        n => Value::Float((numbers[n / 2 - 1] + numbers[n / 2]) / 2.0),
    }
}

fn odd(value: &Value, _: &[Value]) -> bool {
    matches!(value, Value::Int(n) if n % 2 != 0)
}

fn longer_than(value: &Value, params: &[Value]) -> bool {
    match (value, params) {
        (Value::Text(text), [Value::Int(n)]) => text.chars().count() as i64 > *n,
        _ => false,
    }
}

fn panics(_: &Value, _: &[Value]) -> bool {
    panic!("an app's bug")
}

#[test]
fn registering_a_taken_name_is_refused() {
    let mut table = table();
    let between = FilterEntry::new("Between", &[], &[ParamType::Column; 2], |_, _| true);
    assert!(table.register_filter("between", between.clone()).is_err());
    assert!(table.register_filter("app.between", between.clone()).is_ok());
    assert!(table.register_filter("app.between", between).is_err());
}

#[test]
fn an_unregistered_name_fails_the_check_before_running() {
    let table = table();
    let query =
        ViewQuery { filter: Some(Filter::named("n", "unknown", Vec::new())), ..Default::default() };
    assert_eq!(check(&table, &query), Err(SourceError::UnknownFunction("unknown".into())));
    assert!(execute(&table, &query).is_err());
    let query =
        ViewQuery { aggregates: vec![Aggregate::named("n", "app.median")], ..Default::default() };
    assert_eq!(check(&table, &query), Err(SourceError::UnknownFunction("app.median".into())));
}

#[test]
fn a_registered_median_works_out() {
    let mut table = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
    for n in [1, 3, 2] {
        table.push(&[Value::Int(n)]).ok();
    }
    table.push(&[Value::Null]).ok();
    let entry = AggregationEntry::new("Median", &[ColumnType::Int, ColumnType::Float], median);
    assert!(table.register_aggregation("app.median", entry).is_ok());
    assert_eq!(total(&table, Aggregate::named("n", "app.median")), Ok(Value::Float(2.0)));
}

#[test]
fn an_aggregation_over_a_type_it_does_not_take_is_refused() {
    let mut table = table();
    let entry = AggregationEntry::new("Median", &[ColumnType::Int], median);
    assert!(table.register_aggregation("app.median", entry).is_ok());
    let wrong = total(&table, Aggregate::named("name", "app.median"));
    assert!(matches!(wrong, Err(SourceError::FunctionMisuse(..))));
    assert!(total(&table, Aggregate::named("n", "app.median")).is_ok());
}

#[test]
fn an_app_filter_keeps_what_it_passes_and_never_a_null() {
    let mut table = table();
    let entry = FilterEntry::new("Odd", &[ColumnType::Int], &[], odd);
    assert!(table.register_filter("app.odd", entry).is_ok());
    let rows = kept(&table, Filter::named("n", "app.odd", Vec::new()));
    assert_eq!(rows, Ok(vec![RowId(1), RowId(2), RowId(6), RowId(7)]));
    let entry = FilterEntry::new(
        "Longer than",
        &[ColumnType::Text],
        &[ParamType::Is(ColumnType::Int)],
        longer_than,
    );
    assert!(table.register_filter("app.longer", entry).is_ok());
    let rows = kept(&table, Filter::named("name", "app.longer", vec![Value::Int(2)]));
    assert_eq!(rows, Ok(vec![RowId(1), RowId(2), RowId(5), RowId(7)]));
}

#[test]
fn parameters_of_the_wrong_type_are_refused() {
    let mut table = table();
    let entry = FilterEntry::new(
        "Longer than",
        &[ColumnType::Text],
        &[ParamType::Is(ColumnType::Int)],
        longer_than,
    );
    assert!(table.register_filter("app.longer", entry).is_ok());
    for params in [vec![], vec![Value::text("2")], vec![Value::Int(1), Value::Int(2)]] {
        let refused = kept(&table, Filter::named("name", "app.longer", params));
        assert!(matches!(refused, Err(SourceError::FunctionMisuse(..))), "{refused:?}");
    }
    let refused = kept(&table, Filter::named("n", "app.longer", vec![Value::Int(2)]));
    assert!(matches!(refused, Err(SourceError::FunctionMisuse(..))));
    let refused =
        kept(&table, Filter::named("n", "between", vec![Value::text("a"), Value::Int(2)]));
    assert!(matches!(refused, Err(SourceError::FunctionMisuse(..))));
}

#[test]
fn a_panicking_filter_refuses_the_query() {
    let mut table = table();
    assert!(table.register_filter("app.bug", FilterEntry::new("Bug", &[], &[], panics)).is_ok());
    let refused = kept(&table, Filter::named("n", "app.bug", Vec::new()));
    assert!(matches!(refused, Err(SourceError::FunctionMisuse(_, "failed when called"))));
}

#[test]
fn built_in_names_give_what_the_comparisons_give() {
    let table = table();
    let pairs = [
        ("eq", Compare::Eq),
        ("ne", Compare::Ne),
        ("lt", Compare::Lt),
        ("le", Compare::Le),
        ("gt", Compare::Gt),
        ("ge", Compare::Ge),
        ("contains", Compare::Contains),
        ("starts_with", Compare::StartsWith),
        ("ends_with", Compare::EndsWith),
        ("eq_ignoring_case", Compare::EqIgnoringCase),
        ("contains_exact", Compare::ContainsExact),
        ("starts_with_exact", Compare::StartsWithExact),
        ("ends_with_exact", Compare::EndsWithExact),
    ];
    let probes = [
        ("name", Value::text("ada")),
        ("name", Value::text("zo")),
        ("name", Value::text("e")),
        ("n", Value::Int(3)),
        ("x", Value::Float(2.5)),
        ("x", Value::Float(f64::NAN)),
    ];
    for (name, compare) in pairs {
        for (column, value) in &probes {
            let by_name = kept(&table, Filter::named(column, name, vec![value.clone()]));
            let column = ColumnId::new(column);
            let by_enum = kept(&table, Filter::Is { column, compare, value: value.clone() });
            match (by_name, by_enum) {
                (Ok(a), Ok(b)) => assert_eq!(a, b, "{name} {value:?}"),
                // A text test with a number is refused by name, as a
                // parameter of the wrong type.
                (Err(SourceError::FunctionMisuse(..)), _) => {}
                (a, b) => panic!("{name} {value:?}: {a:?} {b:?}"),
            }
        }
    }
    let between = kept(&table, Filter::named("n", "between", vec![Value::Int(1), Value::Int(3)]));
    assert_eq!(between, Ok(vec![RowId(1), RowId(2), RowId(3), RowId(6)]));
    let null = kept(&table, Filter::named("x", "is_null", Vec::new()));
    assert_eq!(null, kept(&table, Filter::IsNull { column: ColumnId::new("x") }));
    for (name, function) in Functions::BUILTIN_AGGREGATIONS.iter().zip([
        AggregateFn::Count,
        AggregateFn::CountValues,
        AggregateFn::CountDistinct,
        AggregateFn::Sum,
        AggregateFn::Average,
        AggregateFn::Min,
        AggregateFn::Max,
    ]) {
        for column in ["name", "n", "x"] {
            let by_name = total(&table, Aggregate::named(column, name));
            let by_enum = total(&table, Aggregate::new(column, function));
            assert_eq!(format!("{by_name:?}"), format!("{by_enum:?}"), "{name} {column}");
        }
    }
}

#[test]
fn random_parameters_for_every_built_in_never_panic() {
    let table = table();
    let values = [
        Value::Null,
        Value::Int(i64::MIN),
        Value::Float(f64::NAN),
        Value::Float(f64::INFINITY),
        Value::text(""),
        Value::text("Ä"),
        Value::Bool(true),
        Value::Date(-1),
        Value::Ref(u64::MAX),
    ];
    let mut seed = 0x2545_f491_4f6c_dd1d_u64;
    let mut next = |n: usize| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        (seed % n as u64) as usize
    };
    for _ in 0..500 {
        let name = Functions::BUILTIN_FILTERS[next(Functions::BUILTIN_FILTERS.len())];
        let column = ["name", "n", "x", "missing"][next(4)];
        let params = (0..next(4)).map(|_| values[next(values.len())].clone()).collect();
        let _ = kept(&table, Filter::named(column, name, params));
    }
}

#[test]
fn a_named_part_reads_and_writes_as_its_name() {
    let filter = Filter::named("n", "app.odd", vec![Value::Int(1)]);
    let json = serde_json::to_string(&filter).unwrap_or_default();
    assert_eq!(serde_json::from_str::<Filter>(&json).ok(), Some(filter));
    let aggregate = Aggregate::named("n", "app.median");
    let json = serde_json::to_string(&aggregate).unwrap_or_default();
    assert!(json.contains("\"Named\":\"app.median\""), "{json}");
    assert_eq!(serde_json::from_str::<Aggregate>(&json).ok(), Some(aggregate));
}
