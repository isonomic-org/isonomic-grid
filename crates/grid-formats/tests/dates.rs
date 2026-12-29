// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Boundaries of dates and date-times as cell text: leap days, year
//! bounds, moments before the epoch, fractions and offsets.

use grid_core::*;
use grid_formats::*;

fn parse(ty: ColumnType, text: &str) -> Result<Value, ParseError> {
    parse_value(text, &ColumnSpec::new("c", "C", ty))
}

fn format(ty: ColumnType, value: &Value) -> String {
    format_value(value, &ColumnSpec::new("c", "C", ty))
}

/// Asserts that a value formats to `text` and that `text` reads back
/// as the value.
fn round_trip(ty: ColumnType, value: Value, text: &str) {
    assert_eq!(format(ty, &value), text, "{ty:?}");
    assert_eq!(parse(ty, text), Ok(value), "{ty:?} {text:?}");
}

fn refused(ty: ColumnType, texts: &[&str]) {
    for text in texts {
        let error = parse(ty, text).expect_err(text);
        assert_eq!((error.expected, error.text.as_str()), (ty, *text));
    }
}

#[test]
fn leap_days_exist_only_in_leap_years() {
    let ty = ColumnType::Date;
    for text in ["2024-02-29", "2000-02-29", "0000-02-29", "0400-02-29", "9996-02-29"] {
        let value = parse(ty, text).expect(text);
        assert_eq!(format(ty, &value), text);
    }
    refused(
        ty,
        &["2023-02-29", "2100-02-29", "1900-02-29", "2200-02-29", "2024-02-30", "2025-02-29"],
    );
    // The day after 28 February is the 29th in a leap year only.
    let before = days_from_date(2024, 2, 28).unwrap();
    assert_eq!(date_from_days(before + 1), (2024, 2, 29));
    assert_eq!(date_from_days(before + 2), (2024, 3, 1));
    let before = days_from_date(2100, 2, 28).unwrap();
    assert_eq!(date_from_days(before + 1), (2100, 3, 1));
    // Leap years before year one follow the same rule.
    assert!(days_from_date(-4, 2, 29).is_some());
    assert!(days_from_date(-100, 2, 29).is_none());
    assert!(days_from_date(-400, 2, 29).is_some());
}

#[test]
fn month_lengths_and_field_ranges_are_checked() {
    for (month, length) in
        [(1, 31), (2, 28), (3, 31), (4, 30), (5, 31), (6, 30), (7, 31), (8, 31), (9, 30)]
            .into_iter()
            .chain([(10, 31), (11, 30), (12, 31)])
    {
        assert!(days_from_date(2026, month, length).is_some(), "{month}");
        assert_eq!(days_from_date(2026, month, length + 1), None, "{month}");
        assert_eq!(days_from_date(2026, month, 0), None, "{month}");
    }
    assert_eq!(days_from_date(2026, 0, 1), None);
    assert_eq!(days_from_date(2026, 13, 1), None);
    assert_eq!(days_from_date(2026, u32::MAX, u32::MAX), None);
    refused(
        ColumnType::Date,
        &[
            "2026-00-10",
            "2026-13-01",
            "2026-04-31",
            "2026-01-00",
            "2026-1-01",
            "2026-01-1",
            "26-01-01",
            "2026-01-01-",
            "2026-01-011",
            "2026/01/01",
            "20260101",
            "2026-01",
            "２０２６-01-01",
            "2026-01-01T00:00",
            "-",
            "--",
            "----",
        ],
    );
}

#[test]
fn years_are_bounded_at_four_digits() {
    assert_eq!(days_from_date(9999, 12, 31), Some(2_932_896));
    assert_eq!(days_from_date(10_000, 1, 1), None);
    assert_eq!(days_from_date(-9999, 1, 1), Some(-4_371_587));
    assert_eq!(days_from_date(-10_000, 12, 31), None);
    assert_eq!(days_from_date(i32::MAX, 1, 1), None);
    assert_eq!(days_from_date(i32::MIN, 1, 1), None);
    assert_eq!(date_from_days(2_932_896), (9999, 12, 31));
    assert_eq!(date_from_days(-4_371_587), (-9999, 1, 1));
    assert_eq!(date_from_days(-719_528), (0, 1, 1));
    assert_eq!(date_from_days(-719_529), (-1, 12, 31));
    round_trip(ColumnType::Date, Value::Date(2_932_896), "9999-12-31");
    round_trip(ColumnType::Date, Value::Date(-719_528), "0000-01-01");
    round_trip(ColumnType::Date, Value::Date(-719_162), "0001-01-01");
    refused(ColumnType::Date, &["10000-01-01", "99999-12-31", "999-01-01"]);
    // Any day count has a calendar date and a text form.
    for days in [i32::MIN, i32::MIN + 1, -1, 0, i32::MAX - 1, i32::MAX] {
        let (_, month, day) = date_from_days(days);
        assert!((1..=12).contains(&month) && (1..=31).contains(&day), "{days}");
        assert!(!format(ColumnType::Date, &Value::Date(days)).is_empty());
    }
}

#[test]
fn every_day_maps_to_one_date_and_back() {
    // Each day of eight centuries, then a coarse walk over all the
    // years a date can name.
    let first = days_from_date(1600, 1, 1).unwrap();
    let last = days_from_date(2400, 12, 31).unwrap();
    let mut previous = date_from_days(first - 1);
    for days in first..=last {
        let date = date_from_days(days);
        assert!(date > previous, "{days}");
        assert_eq!(days_from_date(date.0, date.1, date.2), Some(days));
        previous = date;
    }
    for days in (-4_371_587..=2_932_896).step_by(997) {
        let (year, month, day) = date_from_days(days);
        assert_eq!(days_from_date(year, month, day), Some(days));
    }
    for days in (-719_528..=2_932_896).step_by(4_999) {
        let text = format(ColumnType::Date, &Value::Date(days));
        assert_eq!(text.len(), 10, "{text}");
        assert_eq!(parse(ColumnType::Date, &text), Ok(Value::Date(days)), "{text}");
    }
}

#[test]
fn moments_before_the_epoch_count_backwards() {
    let ty = ColumnType::DateTime;
    round_trip(ty, Value::DateTime(0), "1970-01-01T00:00:00Z");
    round_trip(ty, Value::DateTime(1), "1970-01-01T00:00:00.000001Z");
    round_trip(ty, Value::DateTime(-1), "1969-12-31T23:59:59.999999Z");
    round_trip(ty, Value::DateTime(-1_000_000), "1969-12-31T23:59:59Z");
    round_trip(ty, Value::DateTime(-86_400_000_000), "1969-12-31T00:00:00Z");
    round_trip(ty, Value::DateTime(-86_400_000_001), "1969-12-30T23:59:59.999999Z");
    round_trip(ty, Value::DateTime(253_402_300_799_999_999), "9999-12-31T23:59:59.999999Z");
    round_trip(ty, Value::DateTime(-62_167_219_200_000_000), "0000-01-01T00:00:00Z");
    assert_eq!(datetime_from_micros(-1), (-1, 86_399_999_999));
    assert_eq!(datetime_from_micros(-86_400_000_000), (-1, 0));
    assert_eq!(datetime_from_micros(86_399_999_999), (0, 86_399_999_999));
    for micros in [i64::MIN, i64::MIN + 1, i64::MAX - 1, i64::MAX] {
        let (_, rest) = datetime_from_micros(micros);
        assert!((0..86_400_000_000).contains(&rest), "{micros}");
        assert!(format(ty, &Value::DateTime(micros)).ends_with('Z'));
    }
    assert_eq!(micros_from_datetime(-1, 23, 59, 59, 999_999), Some(-1));
    assert_eq!(micros_from_datetime(0, 24, 0, 0, 0), None);
    assert_eq!(micros_from_datetime(0, 0, 60, 0, 0), None);
    assert_eq!(micros_from_datetime(0, 0, 0, 60, 0), None);
    assert_eq!(micros_from_datetime(0, 0, 0, 0, 1_000_000), None);
    assert_eq!(micros_from_datetime(0, u32::MAX, u32::MAX, u32::MAX, u32::MAX), None);
}

#[test]
fn fractions_of_a_second_stop_at_microseconds() {
    let ty = ColumnType::DateTime;
    let base = 1_767_225_600_000_000; // 2026-01-01T00:00:00Z
    for (text, micros) in [
        ("2026-01-01T00:00:00.5", 500_000),
        ("2026-01-01T00:00:00.000001", 1),
        ("2026-01-01T00:00:00.123456", 123_456),
        ("2026-01-01T00:00:00.1234567", 123_456),
        ("2026-01-01T00:00:00.999999999", 999_999),
        ("2026-01-01 00:00:00.25Z", 250_000),
        ("2026-01-01T01:00:00.75+01:00", 750_000),
        ("2026-01-01T23:59:59", 86_399_000_000),
        (" 2026-01-01T00:00z ", 0),
    ] {
        assert_eq!(parse(ty, text), Ok(Value::DateTime(base + micros)), "{text}");
    }
    refused(
        ty,
        &[
            "2026-01-01T00:00:00.1234567891",
            "2026-01-01T00:00:00.-5",
            "2026-01-01T00:00:00.5é",
            "2026-01-01T00:00:00,5",
            "2026-01-01T23:59:60",
            "2026-01-01T00:60",
            "2026-01-01T00:00:00:00",
            "2026-01-01T",
            "2026-01-01T:",
            "2026-01-01T00",
            "2026-01-01TT00:00",
            "2026-01-01  00:00",
            "2026-01-01t00:00",
            "2026-01-01T00:00 Z",
            "2026-01-01T00:00Zjunk",
            "2026-01-01T00:00zZ",
            "2026-01-01T00:00+0530",
            "2026-01-01T00:00+",
            "2026-01-01T00:00+:",
            "2026-02-30T00:00",
            "T00:00",
            "é2026-01-01T00:00",
        ],
    );
}

#[test]
fn offsets_move_a_moment_across_midnight_and_new_year() {
    let ty = ColumnType::DateTime;
    let midnight = parse(ty, "2026-01-01T00:00:00Z").unwrap();
    for text in [
        "2026-01-01T01:00+01:00",
        "2025-12-31T19:00:00-05:00",
        "2026-01-01T05:30:00.000+05:30",
        "2025-12-31T23:15-00:45",
        "2026-01-01T00:00+00:00",
        "2026-01-01T00:00-00:00",
    ] {
        assert_eq!(parse(ty, text), Ok(midnight.clone()), "{text}");
    }
    assert_eq!(format(ty, &midnight), "2026-01-01T00:00:00Z");
    let leap = parse(ty, "2024-03-01T00:30+01:00").unwrap();
    assert_eq!(format(ty, &leap), "2024-02-29T23:30:00Z");
}

#[test]
fn offsets_too_long_or_out_of_range_are_refused() {
    let ty = ColumnType::DateTime;
    for text in [
        "2020-01-01T00:00+999999999999999999:00",
        "2020-01-01T00:00-1000000000000:00",
        "2020-01-01T00:00+0:999999999999999999",
        "2020-01-01T00:00+99:99",
        "2020-01-01T00:00+18:01",
        "2020-01-01T00:00-19:00",
        "2020-01-01T00:00+05:60",
        "2020-01-01T00:00++5:00",
        "2020-01-01T00:00+-5:00",
        "2020-01-01T00:00+005:00",
        "2020-01-01T00:00+05:",
    ] {
        assert!(parse(ty, text).is_err(), "{text}");
    }
    let far = [("+18:00", "2019-12-31T06:00:00Z"), ("-18:00", "2020-01-01T18:00:00Z")];
    for (offset, utc) in far {
        let value = parse(ty, &format!("2020-01-01T00:00{offset}")).unwrap();
        assert_eq!(format(ty, &value), utc, "{offset}");
    }
    let short = parse(ty, "2020-01-01T00:00+5:30").unwrap();
    assert_eq!(format(ty, &short), "2019-12-31T18:30:00Z");
}

#[test]
fn years_outside_four_digits_are_written_with_a_sign() {
    round_trip(ColumnType::Date, Value::Date(-719_529), "-0001-12-31");
    round_trip(ColumnType::Date, Value::Date(-800_000), "-0221-09-04");
    round_trip(ColumnType::Date, Value::Date(2_932_897), "+10000-01-01");
    round_trip(ColumnType::Date, Value::Date(i32::MAX), "+5881580-07-11");
    round_trip(ColumnType::Date, Value::Date(i32::MIN), "-5877641-06-23");
    round_trip(ColumnType::DateTime, Value::DateTime(i64::MIN), "-290308-12-21T19:59:05.224192Z");
    round_trip(ColumnType::DateTime, Value::DateTime(i64::MAX), "+294247-01-10T04:00:54.775807Z");
    // A sign may also lead a year inside four digits.
    assert_eq!(parse(ColumnType::Date, "+2026-01-01"), parse(ColumnType::Date, "2026-01-01"));
    assert_eq!(parse(ColumnType::Date, "-0000-01-01"), Ok(Value::Date(-719_528)));
    // A signed year has four digits or more; days past the range and
    // signs inside the date are refused, and nothing panics.
    refused(
        ColumnType::Date,
        &[
            "-221-09-04",
            "+999-01-01",
            "+5881580-07-12",
            "-5877641-06-22",
            "+999999999999-01-01",
            "+9999999999999-01-01",
            "-+2026-01-01",
            "+-2026-01-01",
            "2026-+1-01",
            "2026-01--1",
            "+",
        ],
    );
    refused(
        ColumnType::DateTime,
        &[
            "+294247-01-10T04:00:54.775808Z",
            "-290308-12-21T19:59:05.224191Z",
            "+5881580-07-11T00:00",
        ],
    );
    assert_eq!(micros_from_datetime(i32::MAX, 23, 59, 59, 999_999), None);
    assert_eq!(micros_from_datetime(i32::MIN, 0, 0, 0, 0), None);
    assert_eq!(micros_from_datetime(106_751_992, 0, 0, 0, 0), None);
}
