// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_core::Value;
use grid_interact::fill_series;

fn texts(values: &[Value]) -> Vec<&str> {
    values.iter().map(|value| value.as_str().unwrap_or("?")).collect()
}

#[test]
fn numbers_and_dates_continue_by_their_step() {
    let ints = fill_series(&[Value::Int(1), Value::Int(3)], 3);
    assert_eq!(ints, [Value::Int(5), Value::Int(7), Value::Int(9)]);
    let down = fill_series(&[Value::Int(10), Value::Int(7), Value::Int(4)], 2);
    assert_eq!(down, [Value::Int(1), Value::Int(-2)]);
    let floats = fill_series(&[Value::Float(0.1), Value::Float(0.2)], 2);
    let close = |value: &Value, want: f64| (value.as_f64().unwrap() - want).abs() < 1e-12;
    assert!(close(&floats[0], 0.3) && close(&floats[1], 0.4));
    let days = fill_series(&[Value::Date(100), Value::Date(107)], 2);
    assert_eq!(days, [Value::Date(114), Value::Date(121)]);
    let times = fill_series(&[Value::DateTime(0), Value::DateTime(60)], 1);
    assert_eq!(times, [Value::DateTime(120)]);
}

#[test]
fn numbered_text_continues_and_keeps_padding() {
    let items = fill_series(&[Value::text("item 2"), Value::text("item 4")], 2);
    assert_eq!(texts(&items), ["item 6", "item 8"]);
    let padded = fill_series(&[Value::text("A-008"), Value::text("A-009")], 2);
    assert_eq!(texts(&padded), ["A-010", "A-011"]);
    // Different text before the number is a pattern, not a series.
    let mixed = fill_series(&[Value::text("a1"), Value::text("b2")], 3);
    assert_eq!(texts(&mixed), ["a1", "b2", "a1"]);
}

#[test]
fn anything_else_repeats_the_seed() {
    assert_eq!(fill_series(&[Value::Int(5)], 3), [Value::Int(5), Value::Int(5), Value::Int(5)]);
    let uneven = fill_series(&[Value::Int(1), Value::Int(2), Value::Int(4)], 4);
    assert_eq!(uneven, [Value::Int(1), Value::Int(2), Value::Int(4), Value::Int(1)]);
    let words = fill_series(&[Value::text("yes"), Value::text("no")], 3);
    assert_eq!(texts(&words), ["yes", "no", "yes"]);
    let mixed = fill_series(&[Value::Int(1), Value::Float(2.0)], 2);
    assert_eq!(mixed, [Value::Int(1), Value::Float(2.0)]);
    let with_null = fill_series(&[Value::Int(1), Value::Null], 2);
    assert_eq!(with_null, [Value::Int(1), Value::Null]);
    assert_eq!(fill_series(&[], 2), [Value::Null, Value::Null]);
    assert!(fill_series(&[Value::Int(1), Value::Int(2)], 0).is_empty());
}

#[test]
fn a_series_that_would_overflow_repeats_instead() {
    let near = [Value::Int(i64::MAX - 1), Value::Int(i64::MAX)];
    assert_eq!(fill_series(&near, 2), near.to_vec());
    let wide = [Value::Int(i64::MIN), Value::Int(i64::MAX)];
    assert_eq!(fill_series(&wide, 1), [Value::Int(i64::MIN)]);
    let days = [Value::Date(i32::MAX - 1), Value::Date(i32::MAX)];
    assert_eq!(fill_series(&days, 1), [Value::Date(i32::MAX - 1)]);
    let nan = [Value::Float(1.0), Value::Float(f64::NAN)];
    assert_eq!(fill_series(&nan, 1)[0], Value::Float(1.0));
    let big = [Value::text("n999999999999999998"), Value::text("n999999999999999999")];
    assert_eq!(texts(&fill_series(&big, 1)), ["n1000000000000000000"]);
    // Numbers of more than 18 digits are not read as a series.
    let huge = [Value::text("n9223372036854775806"), Value::text("n9223372036854775807")];
    assert_eq!(texts(&fill_series(&huge, 1)), ["n9223372036854775806"]);
}
