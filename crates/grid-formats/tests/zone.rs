// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dates, date-times in a view's zone and durations on a clock.

use grid_core::{ColumnSpec, ColumnType, Value};
use grid_formats::{
    display_in, display_value, duration_text, format_in, format_value, parse_in, parse_value,
};

fn spec(ty: ColumnType) -> ColumnSpec {
    ColumnSpec::new("c", "C", ty)
}

#[test]
fn a_leap_day_reads_and_a_missing_one_is_refused() {
    let dates = spec(ColumnType::Date);
    assert_eq!(parse_value("2024-02-29", &dates), Ok(Value::Date(19_782)));
    assert!(parse_value("2023-02-29", &dates).is_err());
    assert_eq!(parse_value("1900-01-01", &dates), Ok(Value::Date(-25_567)));
    // A year past 9999 is written with a sign, and reads back.
    let far = parse_value("+10000-01-01", &dates).unwrap();
    assert_eq!(format_value(&far, &dates), "+10000-01-01");
}

#[test]
fn nonsense_moments_are_errors_not_panics() {
    let moments = spec(ColumnType::DateTime);
    for text in ["9999-99-99T99:99", "2026-01-01T24:00", "2026-01-01T12:60", "T", "2026-01-01T"] {
        assert!(parse_value(text, &moments).is_err(), "{text}");
        assert!(parse_in(text, &moments, 60).is_err(), "{text}");
    }
}

#[test]
fn a_moment_shows_in_the_view_zone_and_lands_on_its_local_day() {
    let moments = spec(ColumnType::DateTime);
    let late = parse_value("2026-03-01T23:30Z", &moments).unwrap();
    // East of UTC, half past eleven at night is already the next day.
    assert_eq!(display_in(&late, &moments, 60), "2026-03-02T00:30:00+01:00");
    assert_eq!(display_in(&late, &moments, -300), "2026-03-01T18:30:00-05:00");
    assert_eq!(display_in(&late, &moments, 0), "2026-03-01T23:30:00Z");
    // A zone change re-formats the same stored moment.
    assert_eq!(parse_value(&format_in(&late, &moments, 330), &moments), Ok(late.clone()));
}

#[test]
fn a_moment_typed_without_an_offset_is_local_to_the_view() {
    let moments = spec(ColumnType::DateTime);
    let utc = parse_value("2026-03-01T22:30Z", &moments).unwrap();
    assert_eq!(parse_in("2026-03-01 23:30", &moments, 60), Ok(utc.clone()));
    assert_eq!(parse_in("2026-03-01T23:30:00", &moments, 60), Ok(utc.clone()));
    // An offset written wins over the view's.
    assert_eq!(parse_in("2026-03-01T22:30Z", &moments, 60), Ok(utc.clone()));
    assert_eq!(parse_in("2026-03-01T17:30-05:00", &moments, 60), Ok(utc));
    // Dates have no zone.
    let dates = spec(ColumnType::Date);
    assert_eq!(parse_in("2026-03-01", &dates, 60), parse_value("2026-03-01", &dates));
}

#[test]
fn ten_thousand_seeded_moments_read_back_in_any_zone() {
    let moments = spec(ColumnType::DateTime);
    let mut seed: u64 = 11;
    for _ in 0..10_000 {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
        let micros = (seed >> 8) as i64 % 250_000_000_000_000_000;
        let zone = (seed % 1_441) as i32 - 720;
        let value = Value::DateTime(micros);
        let text = format_in(&value, &moments, zone);
        assert_eq!(parse_value(&text, &moments), Ok(value.clone()), "{text}");
        assert_eq!(parse_in(&text, &moments, zone), Ok(value), "{text}");
    }
}

#[test]
fn a_duration_shows_on_a_clock_and_reads_back() {
    let span = spec(ColumnType::Duration);
    assert_eq!(display_value(&Value::Duration(3_723_000_000), &span), "1:02:03");
    assert_eq!(display_value(&Value::Duration(1_500_000), &span), "0:00:01.5");
    assert_eq!(display_value(&Value::Duration(-90_000_000), &span), "-0:01:30");
    assert_eq!(display_value(&Value::Duration(90_000_000_000), &span), "25:00:00");
    // The plain form stays seconds.
    assert_eq!(format_value(&Value::Duration(1_500_000), &span), "1.5");
    for micros in [0, 1, -1, 3_723_000_001, i64::MAX, i64::MIN, i64::MIN + 1] {
        let text = duration_text(micros);
        assert_eq!(parse_value(&text, &span), Ok(Value::Duration(micros)), "{text}");
    }
    assert_eq!(parse_value("1:30", &span), Ok(Value::Duration(5_400_000_000)));
    for bad in ["1:60", "1:5", "1:00:60", "::", "1:00:00.1234567", "99999999999999:00:00"] {
        assert!(parse_value(bad, &span).is_err(), "{bad}");
    }
}
