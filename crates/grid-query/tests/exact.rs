// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Exact ordering of decimals, date-times, durations and references,
//! the filter depth limit, the distinct count and exact decimal sums.

use std::cmp::Ordering;

use grid_core::limits::MAX_FILTER_DEPTH;
use grid_core::*;
use grid_query::*;

fn dec(mantissa: i128, scale: u8) -> Value {
    Value::Decimal(Decimal { mantissa, scale })
}

fn table(ty: ColumnType, values: &[Value]) -> Table {
    let mut table = Table::new(vec![ColumnSpec::new("v", "V", ty)]);
    for value in values {
        table.push(std::slice::from_ref(value)).unwrap();
    }
    table
}

fn sorted(table: &Table, direction: Direction) -> Vec<Value> {
    let query = ViewQuery {
        sort: vec![SortKey { column: ColumnId::new("v"), direction }],
        ..ViewQuery::default()
    };
    let result = execute(table, &query).unwrap();
    result
        .rows
        .iter()
        .map(|row| match row {
            ViewRow::Data { row, .. } => table.get(*row as usize, 0),
            ViewRow::Group { .. } => Value::Null,
        })
        .collect()
}

fn kept(table: &Table, compare: Compare, value: Value) -> Vec<u32> {
    let filter = Filter::Is { column: ColumnId::new("v"), compare, value };
    matching(table, &filter).unwrap().ones()
}

fn total(table: &Table, function: AggregateFn) -> Value {
    let rows: Vec<u32> = (0..table.len() as u32).collect();
    aggregate(table, 0, function, &rows)
}

#[test]
fn decimals_compare_by_exact_value_across_scales() {
    let close = [dec(9_007_199_254_740_993, 2), dec(9_007_199_254_740_992, 2)];
    assert_eq!(compare(&close[0], &close[1]), Ordering::Greater);
    assert_eq!(compare(&dec(3, 1), &dec(3 * 10i128.pow(22), 23)), Ordering::Equal);
    assert_eq!(compare(&dec(15, 1), &dec(150, 2)), Ordering::Equal);
    assert_eq!(compare(&dec(-15, 1), &dec(-151, 2)), Ordering::Greater);
    assert_eq!(compare(&dec(-1, 0), &dec(1, 30)), Ordering::Less);
    assert_eq!(compare(&dec(0, 0), &dec(0, 200)), Ordering::Equal);
    // A mantissa that cannot be brought to the finer scale is larger.
    assert_eq!(compare(&dec(i128::MAX, 0), &dec(i128::MAX, 1)), Ordering::Greater);
    assert_eq!(compare(&dec(i128::MIN, 0), &dec(i128::MIN, 1)), Ordering::Less);
    assert_eq!(compare(&dec(1, 255), &dec(2, 0)), Ordering::Less);
    // Whole numbers and decimals compare exactly too.
    assert_eq!(
        compare(&Value::Int(i64::MAX), &dec(i128::from(i64::MAX) * 10 + 1, 1)),
        Ordering::Less
    );
    assert_eq!(compare(&dec(20, 1), &Value::Int(2)), Ordering::Equal);

    let table = table(ColumnType::Decimal, &[close[0].clone(), Value::Null, close[1].clone()]);
    assert_eq!(
        sorted(&table, Direction::Ascending),
        [close[1].clone(), close[0].clone(), Value::Null]
    );
    assert_eq!(
        sorted(&table, Direction::Descending),
        [close[0].clone(), close[1].clone(), Value::Null]
    );
    assert_eq!(kept(&table, Compare::Eq, close[0].clone()), [0]);
    assert_eq!(kept(&table, Compare::Lt, close[0].clone()), [2]);
}

#[test]
fn equal_decimals_at_different_scales_form_one_group() {
    let table = table(ColumnType::Decimal, &[dec(3, 1), dec(30, 2), dec(31, 2)]);
    let query = ViewQuery {
        group_by: vec![ColumnId::new("v")],
        expanded: Expansion::None,
        ..ViewQuery::default()
    };
    let counts: Vec<usize> = execute(&table, &query)
        .unwrap()
        .rows
        .iter()
        .map(|row| match row {
            ViewRow::Group { count, .. } => *count,
            ViewRow::Data { .. } => 0,
        })
        .collect();
    assert_eq!(counts, [2, 1]);
}

#[test]
fn compare_agrees_with_the_sort_for_times_and_references() {
    let cases = [
        (ColumnType::DateTime, Value::DateTime(i64::MAX - 1), Value::DateTime(i64::MAX)),
        (ColumnType::Duration, Value::Duration(1 << 53), Value::Duration((1 << 53) + 1)),
        (ColumnType::Ref, Value::Ref(1), Value::Ref(1 << 63)),
        (ColumnType::Ref, Value::Ref(1 << 63), Value::Ref(u64::MAX)),
        (ColumnType::Date, Value::Date(i32::MIN), Value::Date(i32::MAX)),
    ];
    for (ty, low, high) in cases {
        assert_eq!(compare(&low, &high), Ordering::Less, "{low:?} {high:?}");
        assert_eq!(compare(&high, &low), Ordering::Greater);
        let table = table(ty, &[high.clone(), low.clone()]);
        assert_eq!(sorted(&table, Direction::Ascending), [low.clone(), high.clone()]);
        assert_eq!(sorted(&table, Direction::Descending), [high.clone(), low.clone()]);
        assert_eq!(kept(&table, Compare::Gt, low.clone()), [0]);
        assert_eq!(kept(&table, Compare::Le, low), [1]);
        assert_eq!(total(&table, AggregateFn::Max), high);
    }
}

#[test]
fn a_reference_filter_keeps_the_sign_of_a_number_operand() {
    let table = table(ColumnType::Ref, &[Value::Ref(0), Value::Ref(u64::MAX), Value::Null]);
    assert_eq!(kept(&table, Compare::Ge, Value::Int(-1)), [0, 1]);
    assert_eq!(kept(&table, Compare::Lt, Value::Int(-1)), Vec::<u32>::new());
    assert_eq!(kept(&table, Compare::Ne, Value::Int(-1)), [0, 1]);
    assert_eq!(kept(&table, Compare::Gt, Value::Int(0)), [1]);
    assert_eq!(kept(&table, Compare::Eq, Value::Ref(u64::MAX)), [1]);
    assert_eq!(kept(&table, Compare::Lt, Value::Ref(u64::MAX)), [0]);
}

#[test]
fn a_reference_filter_reads_references_as_unsigned_against_a_float() {
    let table = table(ColumnType::Ref, &[Value::Ref(0), Value::Ref(u64::MAX), Value::Null]);
    assert_eq!(kept(&table, Compare::Gt, Value::Float(0.5)), [1]);
    assert_eq!(kept(&table, Compare::Lt, Value::Float(0.5)), [0]);
    assert_eq!(kept(&table, Compare::Ge, Value::Float(-1.0)), [0, 1]);
    assert_eq!(kept(&table, Compare::Gt, Value::Float(1.8e19)), [1]);
}

#[test]
fn a_large_reference_operand_lies_above_every_integer() {
    let table =
        table(ColumnType::Int, &[Value::Int(i64::MIN), Value::Int(-1), Value::Int(i64::MAX)]);
    assert_eq!(kept(&table, Compare::Ge, Value::Ref(u64::MAX)), Vec::<u32>::new());
    assert_eq!(kept(&table, Compare::Lt, Value::Ref(u64::MAX)), [0, 1, 2]);
    assert_eq!(kept(&table, Compare::Eq, Value::Ref(i64::MAX as u64)), [2]);
    assert_eq!(kept(&table, Compare::Lt, Value::Ref(1u64 << 63)), [0, 1, 2]);
}

#[test]
fn a_filter_past_the_depth_limit_is_refused() {
    let table = table(ColumnType::Int, &[Value::Int(1), Value::Null]);
    let nested = |depth: usize| {
        let mut filter = Filter::IsNull { column: ColumnId::new("v") };
        for _ in 1..depth {
            filter = Filter::Not(Box::new(filter));
        }
        filter
    };
    assert!(!nested(MAX_FILTER_DEPTH).deeper_than(MAX_FILTER_DEPTH));
    assert!(matching(&table, &nested(MAX_FILTER_DEPTH)).is_ok());
    let refused = SourceError::Limit("filter depth");
    assert_eq!(matching(&table, &nested(MAX_FILTER_DEPTH + 1)).err(), Some(refused.clone()));
    // Far past the limit the answer is the same error, not an abort.
    let deep = nested(200_000);
    let query = ViewQuery { filter: Some(deep), ..ViewQuery::default() };
    assert_eq!(execute(&table, &query).err(), Some(refused.clone()));
    // Width is not depth.
    let wide = Filter::Any(vec![nested(MAX_FILTER_DEPTH - 1); 500]);
    assert!(matching(&table, &wide).is_ok());
    let wide = Filter::All(vec![nested(MAX_FILTER_DEPTH); 2]);
    assert_eq!(matching(&table, &wide).err(), Some(refused));
    // Dropping so deep a tree recurses; leave it be.
    std::mem::forget(query);
}

#[test]
fn distinct_count_skips_nulls_and_counts_each_value_once() {
    let text = ["b", "B", "b", "", "é", "e"].map(Value::text);
    let mut values = text.to_vec();
    values.push(Value::Null);
    let table_text = table(ColumnType::Text, &values);
    assert_eq!(total(&table_text, AggregateFn::CountDistinct), Value::Int(5));
    // Only the given rows count, whatever else the dictionary holds.
    let some = aggregate(&table_text, 0, AggregateFn::CountDistinct, &[0, 2, 3, 6]);
    assert_eq!(some, Value::Int(2));
    let bools = [true, false, true].map(Value::Bool);
    assert_eq!(total(&table(ColumnType::Bool, &bools), AggregateFn::CountDistinct), Value::Int(2));
    let ints = [3, -1, 3, i64::MAX].map(Value::Int);
    assert_eq!(total(&table(ColumnType::Int, &ints), AggregateFn::CountDistinct), Value::Int(3));

    let floats = [0.0, -0.0, 1.5, f64::NAN, f64::NAN, f64::INFINITY].map(Value::Float);
    let table_float = table(ColumnType::Float, &floats);
    assert_eq!(total(&table_float, AggregateFn::CountDistinct), Value::Int(4));

    let decimals = [dec(3, 1), dec(30, 2), dec(31, 2), Value::Null];
    let table_decimal = table(ColumnType::Decimal, &decimals);
    assert_eq!(total(&table_decimal, AggregateFn::CountDistinct), Value::Int(2));

    let empty = table(ColumnType::Int, &[Value::Null, Value::Null]);
    assert_eq!(total(&empty, AggregateFn::CountDistinct), Value::Int(0));
    assert_eq!(aggregate(&empty, 9, AggregateFn::CountDistinct, &[0]), Value::Null);
}

#[test]
fn a_sum_of_decimals_is_exact() {
    let tenths = vec![dec(1, 1); 10];
    assert_eq!(total(&table(ColumnType::Decimal, &tenths), AggregateFn::Sum), dec(10, 1));

    let mixed = [dec(9_007_199_254_740_993, 2), dec(1, 4), Value::Null, dec(-5, 0)];
    assert_eq!(
        total(&table(ColumnType::Decimal, &mixed), AggregateFn::Sum),
        dec(900_719_925_474_099_300 + 1 - 50_000, 4)
    );
    assert_eq!(total(&table(ColumnType::Decimal, &[Value::Null]), AggregateFn::Sum), Value::Null);
    // A sum past the range falls back to a float instead of failing.
    let huge = [dec(i128::MAX, 0), dec(i128::MAX, 0)];
    assert!(matches!(
        total(&table(ColumnType::Decimal, &huge), AggregateFn::Sum),
        Value::Float(sum) if sum > 1e38
    ));
    let scales = [dec(i128::MAX, 0), dec(1, 40)];
    assert!(matches!(
        total(&table(ColumnType::Decimal, &scales), AggregateFn::Sum),
        Value::Float(_)
    ));
}

#[test]
fn a_set_of_choices_counts_toward_the_cell_size() {
    let limits = Limits { cell_bytes: 16, ..Limits::default() };
    let mut table =
        Table::with_limits(vec![ColumnSpec::new("v", "V", ColumnType::Choices)], limits);
    let id = table.push(&[Value::Choices(vec![0; 4])]).unwrap();
    let too_many = Value::Choices(vec![0; 5]);
    assert_eq!(table.push(std::slice::from_ref(&too_many)), Err(SourceError::Limit("cell size")));
    assert_eq!(table.set(id, 0, &too_many), Err(SourceError::Limit("cell size")));
    assert_eq!(table.len(), 1);
}

/// `compare` and the filters give one answer for every pair of cell
/// and operand, in both directions of `compare`.
fn assert_compare_agrees_with_filters(table: &Table, operands: &[Value]) {
    for operand in operands {
        for (test, wanted) in [
            (Compare::Eq, Ordering::Equal),
            (Compare::Lt, Ordering::Less),
            (Compare::Gt, Ordering::Greater),
        ] {
            let by_compare: Vec<u32> = (0..table.len())
                .filter(|&row| !table.get(row, 0).is_null())
                .filter(|&row| compare(&table.get(row, 0), operand) == wanted)
                .map(|row| row as u32)
                .collect();
            assert_eq!(kept(table, test, operand.clone()), by_compare, "{test:?} {operand:?}");
        }
        for row in 0..table.len() {
            let cell = table.get(row, 0);
            if !cell.is_null() {
                assert_eq!(compare(&cell, operand), compare(operand, &cell).reverse());
            }
        }
    }
}

#[test]
fn references_compare_with_floats_and_integers_exactly_and_unsigned() {
    let big = 1u64 << 53;
    let refs = [Value::Ref(0), Value::Ref(big + 1), Value::Ref(u64::MAX), Value::Null];
    let floats = [Value::Float(big as f64), Value::Float(-1.0), Value::Float(1.9e19)];
    let operands: Vec<Value> = floats
        .iter()
        .cloned()
        .chain([Value::Float(0.0), Value::Float(f64::NAN), Value::Int(-1), Value::Int(0)])
        .chain([Value::Ref(big + 1), Value::Ref(u64::MAX)])
        .collect();
    assert_compare_agrees_with_filters(&table(ColumnType::Ref, &refs), &operands);
    assert_eq!(compare(&Value::Ref(big + 1), &Value::Float(big as f64)), Ordering::Greater);
    assert_eq!(compare(&Value::Ref(u64::MAX), &Value::Float(1.9e19)), Ordering::Less);
    assert_eq!(compare(&Value::Ref(u64::MAX), &Value::Int(-1)), Ordering::Greater);
    assert_eq!(compare(&Value::Ref(0), &Value::Float(0.0)), Ordering::Equal);
    // A float column against references, and integers against them.
    let cells = [Value::Float(big as f64), Value::Float(-0.5), Value::Float(f64::NAN)];
    let refs = [Value::Ref(big), Value::Ref(big + 1), Value::Ref(u64::MAX), Value::Ref(0)];
    assert_compare_agrees_with_filters(&table(ColumnType::Float, &cells), &refs);
    let ints = [Value::Int(i64::MIN), Value::Int(-1), Value::Int(i64::MAX)];
    assert_compare_agrees_with_filters(&table(ColumnType::Int, &ints), &refs);
}

#[test]
fn decimals_of_the_largest_scale_compare_and_add_without_failing() {
    let tiny = dec(1, 255);
    assert_eq!(compare(&tiny, &dec(i128::MAX, 0)), Ordering::Less);
    assert_eq!(compare(&dec(i128::MAX, 0), &tiny), Ordering::Greater);
    assert_eq!(compare(&dec(i128::MIN, 0), &dec(-1, 255)), Ordering::Less);
    assert_eq!(compare(&dec(i128::MIN, 255), &dec(i128::MAX, 255)), Ordering::Less);
    assert_eq!(compare(&tiny, &dec(10, 255)), Ordering::Less);
    assert_eq!(compare(&tiny, &Value::Int(0)), Ordering::Greater);
    assert_eq!(compare(&dec(-1, 255), &Value::Int(i64::MIN)), Ordering::Greater);
    assert_eq!(compare(&tiny, &Value::Float(0.0)), Ordering::Greater);

    let values = [dec(i128::MAX, 0), tiny.clone(), dec(-1, 255), dec(0, 255), Value::Null];
    let column = table(ColumnType::Decimal, &values);
    assert_eq!(
        sorted(&column, Direction::Ascending),
        [dec(-1, 255), dec(0, 255), tiny.clone(), dec(i128::MAX, 0), Value::Null]
    );
    // Same scale: exact. Brought to scale 255 the largest does not fit,
    // so the sum falls back to a float.
    let same = table(ColumnType::Decimal, &[tiny.clone(), tiny.clone(), dec(-5, 255)]);
    assert_eq!(total(&same, AggregateFn::Sum), dec(-3, 255));
    assert!(matches!(total(&column, AggregateFn::Sum), Value::Float(sum) if sum > 1e38));
    assert!(matches!(total(&column, AggregateFn::Average), Value::Float(_)));
    for function in [AggregateFn::Min, AggregateFn::Max, AggregateFn::CountDistinct] {
        assert!(!total(&column, function).is_null(), "{function:?}");
    }
}
