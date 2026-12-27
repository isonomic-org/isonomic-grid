// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dates and date-times as assistive technology hears them.

use grid_formats::{days_from_date, spoken_date, spoken_date_time};

#[test]
fn a_date_is_heard_with_its_month_named() {
    assert_eq!(spoken_date(days_from_date(2024, 2, 29).unwrap()), "29 February 2024");
    assert_eq!(spoken_date(days_from_date(-44, 3, 15).unwrap()), "15 March -44");
    assert_eq!(spoken_date(days_from_date(9999, 12, 31).unwrap()), "31 December 9999");
    // Past the years text reads, still said whole.
    assert!(spoken_date(i32::MAX).ends_with(" 5881580"), "{}", spoken_date(i32::MAX));
    assert!(!spoken_date(i32::MIN).is_empty());
}

#[test]
fn a_date_time_is_heard_in_its_zone_with_the_zone_said() {
    let micros = 1_709_249_400_000_000; // 2024-02-29T23:30:00Z
    assert_eq!(spoken_date_time(micros, 0), "29 February 2024, 23:30 UTC");
    assert_eq!(spoken_date_time(micros, 60), "1 March 2024, 00:30 UTC+01:00");
    assert_eq!(spoken_date_time(micros + 5_000_000, -300), "29 February 2024, 18:30:05 UTC-05:00");
    // Past 18 hours, or a shift that overflows: said in UTC.
    assert_eq!(spoken_date_time(micros, 24 * 60), "29 February 2024, 23:30 UTC");
    assert!(spoken_date_time(i64::MAX, 60).ends_with(" UTC"));
    assert!(!spoken_date_time(i64::MIN, -60).is_empty());
}
