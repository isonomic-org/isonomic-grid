// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Sort keys at their edges: extreme numbers, the three sort classes,
//! every column type, mixed directions, and ties by row ID.

use grid_core::*;
use grid_query::*;

use Direction::{Ascending as Up, Descending as Down};

fn key(name: &str, direction: Direction) -> SortKey {
    SortKey { column: ColumnId::new(name), direction }
}

/// A table with one column `v` holding `values`, in order. Row IDs
/// start at 1, so a row's ID is its place in `values` plus one.
fn single(spec: ColumnSpec, values: &[Value]) -> Table {
    let mut table = Table::new(vec![spec]);
    for value in values {
        table.push(std::slice::from_ref(value)).unwrap();
    }
    table
}

fn column(ty: ColumnType, values: &[Value]) -> Table {
    single(ColumnSpec::new("v", "V", ty), values)
}

/// The places (in insertion order) of the rows of a result.
fn places(result: &ViewResult) -> Vec<u64> {
    result
        .rows
        .iter()
        .filter_map(|row| match row {
            ViewRow::Data { id, .. } => Some(id.0 - 1),
            ViewRow::Group { .. } => None,
        })
        .collect()
}

fn sorted(table: &Table, sort: Vec<SortKey>) -> Vec<u64> {
    places(&execute(table, &ViewQuery { sort, ..Default::default() }).unwrap())
}

fn both(table: &Table) -> (Vec<u64>, Vec<u64>) {
    (sorted(table, vec![key("v", Up)]), sorted(table, vec![key("v", Down)]))
}

#[test]
fn integers_order_across_their_whole_range() {
    let values = [0, i64::MAX, -1, i64::MIN, 1, i64::MIN + 1, i64::MAX - 1].map(Value::Int);
    let mut values = values.to_vec();
    values.insert(2, Value::Null);
    let (up, down) = both(&column(ColumnType::Int, &values));
    assert_eq!(up, [4, 6, 3, 0, 5, 7, 1, 2]);
    assert_eq!(down, [1, 7, 5, 0, 3, 6, 4, 2]);
}

#[test]
fn floats_order_from_infinity_to_infinity_with_zeros_tied() {
    let tiny = f64::from_bits(1);
    let values = [
        Value::Float(0.0),
        Value::Float(f64::INFINITY),
        Value::Float(f64::NAN),
        Value::Float(-tiny),
        Value::Null,
        Value::Float(-0.0),
        Value::Float(f64::NEG_INFINITY),
        Value::Float(f64::MAX),
        Value::Float(tiny),
        Value::Float(f64::MIN),
        Value::Float(-f64::NAN),
        Value::Float(0.0),
        Value::Float(f64::MIN_POSITIVE),
    ];
    let (up, down) = both(&column(ColumnType::Float, &values));
    // Both zeros are one value, so they stay in row order either way;
    // so do the two not-a-numbers, whatever their sign.
    assert_eq!(up, [6, 9, 3, 0, 5, 11, 8, 12, 7, 1, 2, 10, 4]);
    assert_eq!(down, [1, 7, 12, 8, 0, 5, 11, 3, 9, 6, 2, 10, 4]);
}

#[test]
fn not_a_number_payloads_are_one_value() {
    let quiet = f64::from_bits(0x7ff8_0000_0000_0001);
    let signalling = f64::from_bits(0x7ff0_0000_0000_0001);
    let negative = f64::from_bits(0xfff8_0000_0000_0000);
    let values = [signalling, 1.0, negative, quiet, f64::NAN].map(Value::Float);
    let table = column(ColumnType::Float, &values);
    let (up, down) = both(&table);
    assert_eq!(up, [1, 0, 2, 3, 4]);
    assert_eq!(down, [1, 0, 2, 3, 4]);
    let grouped = ViewQuery { group_by: vec![ColumnId::new("v")], ..Default::default() };
    let groups = execute(&table, &grouped).unwrap();
    let counts: Vec<usize> = groups
        .rows
        .iter()
        .filter_map(|row| match row {
            ViewRow::Group { count, .. } => Some(*count),
            ViewRow::Data { .. } => None,
        })
        .collect();
    assert_eq!(counts, [1, 4], "every not-a-number falls in one group");
}

#[test]
fn an_integer_in_a_float_column_sorts_as_its_number() {
    let values = [Value::Float(2.5), Value::Int(2), Value::Int(-3), Value::Float(-3.5)];
    let (up, down) = both(&column(ColumnType::Float, &values));
    assert_eq!(up, [3, 2, 1, 0]);
    assert_eq!(down, [0, 1, 2, 3]);
}

#[test]
fn dates_and_times_order_exactly_at_their_limits() {
    let dates = [0, i32::MAX, -1, i32::MIN, 1].map(Value::Date);
    let (up, down) = both(&column(ColumnType::Date, &dates));
    assert_eq!(up, [3, 2, 0, 4, 1]);
    assert_eq!(down, [1, 4, 0, 2, 3]);

    // Neighbours a float could not tell apart.
    let times = [i64::MAX, i64::MAX - 1, (1 << 53) + 1, 1 << 53, i64::MIN + 1, i64::MIN, 0];
    let mut values = times.map(Value::DateTime).to_vec();
    values.push(Value::Null);
    let (up, down) = both(&column(ColumnType::DateTime, &values));
    assert_eq!(up, [5, 4, 6, 3, 2, 1, 0, 7]);
    assert_eq!(down, [0, 1, 2, 3, 6, 4, 5, 7]);

    let spans = times.map(Value::Duration);
    let (up, down) = both(&column(ColumnType::Duration, &spans));
    assert_eq!(up, [5, 4, 6, 3, 2, 1, 0]);
    assert_eq!(down, [0, 1, 2, 3, 6, 4, 5]);
}

fn decimal(mantissa: i128, scale: u8) -> Value {
    Value::Decimal(Decimal { mantissa, scale })
}

#[test]
fn decimals_order_by_value_across_scales() {
    let values = [
        decimal(150, 2), // 1.50
        decimal(-5, 1),  // -0.5
        Value::Null,
        decimal(15, 1),   // 1.5, the same value as row 0
        decimal(2, 0),    // 2
        decimal(-49, 2),  // -0.49
        decimal(0, 5),    // 0
        decimal(1499, 3), // 1.499
    ];
    let table = column(ColumnType::Decimal, &values);
    let (up, down) = both(&table);
    assert_eq!(up, [1, 5, 6, 7, 0, 3, 4, 2]);
    assert_eq!(down, [4, 0, 3, 7, 6, 5, 1, 2]);
    let grouped = ViewQuery {
        group_by: vec![ColumnId::new("v")],
        expanded: Expansion::None,
        ..Default::default()
    };
    let groups = execute(&table, &grouped).unwrap();
    assert_eq!(groups.rows.len(), 7, "1.5 and 1.50 are one group, null is its own");
}

#[test]
fn choices_sort_by_option_order_not_by_label() {
    let spec = ColumnSpec::new("v", "V", ColumnType::Choice).choices(&["zebra", "mango", "apple"]);
    let values = [Value::Choice(2), Value::Choice(0), Value::Null, Value::Choice(1)];
    let table = single(spec, &values);
    let (up, down) = both(&table);
    assert_eq!(up, [1, 3, 0, 2]);
    assert_eq!(down, [0, 3, 1, 2]);
}

#[test]
fn the_other_column_types_sort_with_nulls_last() {
    let sets = [vec![1, 2], vec![], vec![1], vec![0, 9], vec![1, 2]].map(Value::Choices);
    let mut values = sets.to_vec();
    values.insert(1, Value::Null);
    let (up, down) = both(&column(ColumnType::Choices, &values));
    assert_eq!(up, [2, 4, 3, 0, 5, 1]);
    assert_eq!(down, [0, 5, 3, 4, 2, 1]);

    let bytes = |b: &[u8]| Value::Bytes(b.into());
    let values = [bytes(&[1, 0]), bytes(&[]), Value::Null, bytes(&[0xff]), bytes(&[1]), bytes(&[])];
    let (up, down) = both(&column(ColumnType::Bytes, &values));
    assert_eq!(up, [1, 5, 4, 0, 3, 2]);
    assert_eq!(down, [3, 0, 4, 1, 5, 2]);

    let custom = |s: &str| Value::Custom(s.into());
    let values = [custom("b"), Value::Null, custom(""), custom("a"), custom("b")];
    let (up, down) = both(&column(ColumnType::Custom, &values));
    assert_eq!(up, [2, 3, 0, 4, 1]);
    assert_eq!(down, [0, 4, 3, 2, 1]);
}

#[test]
fn booleans_sort_false_first_and_nulls_last() {
    let values = [Value::Bool(true), Value::Null, Value::Bool(false), Value::Bool(true)];
    let (up, down) = both(&column(ColumnType::Bool, &values));
    assert_eq!(up, [2, 0, 3, 1]);
    assert_eq!(down, [0, 3, 2, 1]);
}

#[test]
fn empty_text_is_a_value_and_sorts_first() {
    let values = [
        Value::text("b"),
        Value::Null,
        Value::text(""),
        Value::text("B"),
        Value::text(" "),
        Value::text("e\u{301}"), // decomposed: folds to "e"
        Value::text("E"),
        Value::text("é"),
    ];
    let (up, down) = both(&column(ColumnType::Text, &values));
    // Folded form first, then bytes: "E" < "e\u{301}" < "é".
    assert_eq!(up, [2, 4, 3, 0, 6, 5, 7, 1]);
    assert_eq!(down, [7, 5, 6, 0, 3, 4, 2, 1]);
}

fn pairs(rows: &[(Option<i64>, Option<f64>)]) -> Table {
    let specs = vec![
        ColumnSpec::new("a", "A", ColumnType::Int),
        ColumnSpec::new("b", "B", ColumnType::Float),
    ];
    let mut table = Table::new(specs);
    for (a, b) in rows {
        let a = a.map_or(Value::Null, Value::Int);
        let b = b.map_or(Value::Null, Value::Float);
        table.push(&[a, b]).unwrap();
    }
    table
}

#[test]
fn later_keys_order_the_nulls_of_earlier_keys() {
    let table = pairs(&[
        (None, Some(2.0)),
        (Some(1), None),
        (None, None),
        (Some(1), Some(f64::NAN)),
        (None, Some(f64::NAN)),
        (Some(2), Some(-0.0)),
        (None, Some(3.0)),
        (Some(1), Some(5.0)),
        (Some(2), Some(0.0)),
        (None, None),
        (Some(1), Some(f64::NEG_INFINITY)),
    ]);
    assert_eq!(
        sorted(&table, vec![key("a", Up), key("b", Down)]),
        [7, 10, 3, 1, 5, 8, 6, 0, 4, 2, 9]
    );
    assert_eq!(
        sorted(&table, vec![key("a", Down), key("b", Up)]),
        [5, 8, 10, 7, 3, 1, 0, 6, 4, 2, 9]
    );
    assert_eq!(
        sorted(&table, vec![key("a", Down), key("b", Down)]),
        [5, 8, 7, 10, 3, 1, 6, 0, 4, 2, 9]
    );
}

#[test]
fn the_first_key_on_a_column_wins_over_a_repeat() {
    let table = pairs(&[(Some(2), Some(1.0)), (Some(1), Some(1.0)), (Some(3), Some(0.0))]);
    assert_eq!(sorted(&table, vec![key("a", Up), key("a", Down)]), [1, 0, 2]);
    assert_eq!(sorted(&table, vec![key("a", Down), key("a", Up)]), [2, 0, 1]);
    assert_eq!(sorted(&table, vec![key("b", Down), key("b", Up), key("a", Down)]), [0, 1, 2]);
}

#[test]
fn empty_and_single_row_tables_sort() {
    let empty = pairs(&[]);
    let query = ViewQuery { sort: vec![key("a", Down), key("b", Up)], ..Default::default() };
    let result = execute(&empty, &query).unwrap();
    assert!(result.rows.is_empty());
    assert_eq!(result.matched, 0);
    let one = pairs(&[(None, Some(f64::NAN))]);
    assert_eq!(places(&execute(&one, &query).unwrap()), [0]);
    let unknown = ViewQuery { sort: vec![key("a", Up), key("nope", Up)], ..Default::default() };
    assert_eq!(execute(&one, &unknown), Err(SourceError::UnknownColumn));
    assert_eq!(execute(&empty, &unknown), Err(SourceError::UnknownColumn));
}

#[test]
fn ties_follow_row_ids_after_rows_are_put_back() {
    let mut table = pairs(&[
        (Some(1), Some(0.0)),
        (Some(1), Some(-0.0)),
        (Some(1), None),
        (Some(1), Some(0.0)),
        (Some(0), None),
    ]);
    // Put the first two rows back in the other order: table order is
    // now IDs 3, 4, 5, 2, 1.
    for place in [1, 0] {
        let id = RowId(place + 1);
        let values = table.remove(id).unwrap();
        table.restore(id, &values).unwrap();
    }
    assert_eq!(table.row_ids(), [3, 4, 5, 2, 1].map(RowId));
    assert_eq!(sorted(&table, vec![key("a", Down)]), [0, 1, 2, 3, 4]);
    assert_eq!(sorted(&table, vec![key("b", Up)]), [0, 1, 3, 2, 4]);
    assert_eq!(sorted(&table, vec![key("b", Down), key("a", Up)]), [0, 1, 3, 4, 2]);
    // The tie-break holds under a filter that keeps rows out of order.
    let query = ViewQuery {
        sort: vec![key("a", Up)],
        filter: Some(Filter::Is {
            column: ColumnId::new("a"),
            compare: Compare::Eq,
            value: Value::Int(1),
        }),
        ..Default::default()
    };
    assert_eq!(places(&execute(&table, &query).unwrap()), [0, 1, 2, 3]);
    // A new row takes a fresh ID, after every row that ever existed.
    let id = table.push(&[Value::Int(1), Value::Float(0.0)]).unwrap();
    assert!(id > RowId(5), "an ID is never reused");
    assert_eq!(sorted(&table, vec![key("b", Up)]), [0, 1, 3, id.0 - 1, 2, 4]);
}

#[test]
fn sorting_again_gives_the_same_order_and_follows_edits() {
    let table = pairs(&[(Some(3), Some(1.0)), (None, Some(2.0)), (Some(1), Some(f64::NAN))]);
    let mut source = MemorySource::new(table);
    let query = ViewQuery { sort: vec![key("a", Down), key("b", Up)], ..Default::default() };
    let first = places(&source.view(&query).unwrap());
    assert_eq!(first, [0, 2, 1]);
    assert_eq!(places(&source.view(&query).unwrap()), first);
    let set = |row: u64, column: &str, value: Value| Edit::SetCell {
        row: RowId(row),
        column: ColumnId::new(column),
        value,
    };
    source.apply(&[set(2, "a", Value::Int(i64::MAX)), set(1, "a", Value::Null)]).unwrap();
    assert_eq!(places(&source.view(&query).unwrap()), [1, 2, 0]);
    source.apply(&[set(1, "a", Value::Int(i64::MAX))]).unwrap();
    assert_eq!(places(&source.view(&query).unwrap()), [0, 1, 2]);
}

/// Enough rows to take the radix path.
const MANY: u64 = 5_000;

/// A cheap fixed sequence of well-mixed numbers.
fn mix(n: u64) -> u64 {
    let mut x = n.wrapping_add(1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x ^= x >> 31;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^ (x >> 29)
}

/// Checks a one-column sort against the cells' own order: `rank`
/// gives a cell's class and a number that orders as its value does.
fn check_many(table: &Table, rank: impl Fn(&Value) -> (u8, i128)) {
    for direction in [Up, Down] {
        let got = sorted(table, vec![key("v", direction)]);
        let mut want: Vec<u64> = (0..table.len() as u64).collect();
        want.sort_by_key(|place| {
            let (class, value) = rank(&table.get(*place as usize, 0));
            let value = if direction == Down && class == 0 { -value } else { value };
            (class, value, *place)
        });
        assert!(got == want, "{direction:?}");
    }
}

#[test]
fn many_integers_sort_across_the_whole_range() {
    let edges = [i64::MIN, i64::MIN + 1, -1, 0, 1, i64::MAX - 1, i64::MAX];
    let values: Vec<Value> = (0..MANY)
        .map(|n| match mix(n) % 9 {
            0 => Value::Null,
            1 | 2 => Value::Int(edges[(mix(n) >> 8) as usize % edges.len()]),
            3 => Value::Int((mix(n) >> 8) as i64 % 3),
            _ => Value::Int(mix(n ^ 0xabc) as i64),
        })
        .collect();
    let rank = |value: &Value| match value {
        Value::Int(v) | Value::DateTime(v) => (0, i128::from(*v)),
        _ => (2, 0),
    };
    check_many(&column(ColumnType::Int, &values), rank);
    let times: Vec<Value> = values
        .iter()
        .map(|value| match value {
            Value::Int(v) => Value::DateTime(*v),
            _ => Value::Null,
        })
        .collect();
    check_many(&column(ColumnType::DateTime, &times), rank);
}

#[test]
fn many_floats_sort_with_every_special_value() {
    let edges = [
        f64::NEG_INFINITY,
        f64::MIN,
        -f64::from_bits(1),
        -0.0,
        0.0,
        f64::from_bits(1),
        f64::MAX,
        f64::INFINITY,
        f64::NAN,
        -f64::NAN,
    ];
    let values: Vec<Value> = (0..MANY)
        .map(|n| match mix(n) % 7 {
            0 => Value::Null,
            1 | 2 => Value::Float(edges[(mix(n) >> 8) as usize % edges.len()]),
            _ => {
                let any = f64::from_bits(mix(n ^ 0x5555));
                Value::Float(if any.is_nan() { 1.0 } else { any })
            }
        })
        .collect();
    // A float's bits order as the float does once the sign is folded
    // in; both zeros land on 0.
    let rank = |value: &Value| match value {
        Value::Float(v) if v.is_nan() => (1, 0),
        Value::Float(v) => {
            let magnitude = i128::from(v.to_bits() & (u64::MAX >> 1));
            (0, if v.is_sign_negative() { -magnitude } else { magnitude })
        }
        _ => (2, 0),
    };
    check_many(&column(ColumnType::Float, &values), rank);
}

#[test]
fn many_rows_of_one_class_or_one_value_stay_in_row_order() {
    let in_order: Vec<u64> = (0..MANY).collect();
    let same = |ty, value: Value| {
        let table = column(ty, &vec![value; MANY as usize]);
        assert!(both(&table) == (in_order.clone(), in_order.clone()));
    };
    same(ColumnType::Int, Value::Null);
    same(ColumnType::Float, Value::Float(f64::NAN));
    same(ColumnType::Int, Value::Int(i64::MIN));
    same(ColumnType::Text, Value::text(""));
    same(ColumnType::Decimal, decimal(-1, 3));
    // Not-a-number and null only: one class after the other.
    let values: Vec<Value> = (0..MANY)
        .map(|n| if mix(n).is_multiple_of(2) { Value::Null } else { Value::Float(f64::NAN) })
        .collect();
    let rank = |value: &Value| (if value.is_null() { 2 } else { 1 }, 0);
    check_many(&column(ColumnType::Float, &values), rank);
}

#[test]
fn many_decimals_and_booleans_sort() {
    let values: Vec<Value> = (0..MANY)
        .map(|n| match mix(n) % 6 {
            0 => Value::Null,
            // The same amounts written at two scales.
            1 => decimal(i128::from(mix(n) as i16) * 10, 3),
            _ => decimal(i128::from(mix(n) as i16), 2),
        })
        .collect();
    let rank = |value: &Value| match value {
        Value::Decimal(d) if d.scale == 2 => (0, d.mantissa * 10),
        Value::Decimal(d) => (0, d.mantissa),
        Value::Bool(v) => (0, i128::from(*v)),
        _ => (2, 0),
    };
    check_many(&column(ColumnType::Decimal, &values), rank);
    let flags: Vec<Value> = (0..MANY)
        .map(|n| match mix(n) % 3 {
            0 => Value::Null,
            v => Value::Bool(v == 1),
        })
        .collect();
    check_many(&column(ColumnType::Bool, &flags), rank);
}

#[test]
fn many_rows_under_mixed_keys_break_ties_by_row_id() {
    let rows: Vec<(Option<i64>, Option<f64>)> = (0..MANY)
        .map(|n| {
            let r = mix(n);
            let a = (!r.is_multiple_of(5)).then_some((r >> 4) as i64 % 4 - 2);
            let b = match (r >> 16) % 6 {
                0 => None,
                1 => Some(f64::NAN),
                2 => Some(-0.0),
                v => Some(v as f64 - 3.0),
            };
            (a, b)
        })
        .collect();
    let mut table = pairs(&rows);
    for id in [RowId(40), RowId(7), RowId(4_999)] {
        let values = table.remove(id).unwrap();
        table.restore(id, &values).unwrap();
    }
    let cell = |place: u64, column: usize, direction: Direction| {
        let row = table.row_of(RowId(place + 1)).unwrap();
        match table.get(row, column) {
            Value::Null => (2, 0),
            Value::Float(v) if v.is_nan() => (1, 0),
            value => {
                let v = (value.as_f64().unwrap() * 2.0) as i64;
                (0, if direction == Down { -v } else { v })
            }
        }
    };
    for (first, second) in [(Up, Down), (Down, Up), (Down, Down), (Up, Up)] {
        let got = sorted(&table, vec![key("a", first), key("b", second)]);
        let mut want: Vec<u64> = (0..MANY).collect();
        want.sort_by_key(|place| (cell(*place, 0, first), cell(*place, 1, second), *place));
        assert!(got == want, "{first:?} {second:?}");
        let swapped = sorted(&table, vec![key("b", second), key("a", first)]);
        want.sort_by_key(|place| (cell(*place, 1, second), cell(*place, 0, first), *place));
        assert!(swapped == want, "swapped {first:?} {second:?}");
    }
    // A filter that leaves nothing, and one that leaves a few rows.
    let keep = |compare, value| ViewQuery {
        sort: vec![key("b", Down)],
        filter: Some(Filter::Is { column: ColumnId::new("a"), compare, value }),
        ..Default::default()
    };
    assert!(execute(&table, &keep(Compare::Gt, Value::Int(99))).unwrap().rows.is_empty());
    let some = places(&execute(&table, &keep(Compare::Eq, Value::Int(1))).unwrap());
    let mut want: Vec<u64> = (0..MANY).filter(|place| cell(*place, 0, Up) == (0, 2)).collect();
    want.sort_by_key(|place| (cell(*place, 1, Down), *place));
    assert!(some == want && !some.is_empty());
}
