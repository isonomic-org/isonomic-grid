// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dates and date-times as assistive technology hears them: the month
//! by its full name, so "03/04" is never read two ways.

use crate::{date_from_days, datetime_from_micros};

/// The months' full names, January first.
pub const MONTH_NAMES: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// The most minutes a zone is east or west of UTC.
const MOST_OFFSET: i32 = 18 * 60;

/// A date with its month named: "3 April 2024". A year before 1 is
/// read with its sign, "1 January -44".
pub fn spoken_date(days: i32) -> String {
    let (year, month, day) = date_from_days(days);
    let name = MONTH_NAMES.get(month as usize - 1).copied().unwrap_or_default();
    format!("{day} {name} {year}")
}

/// A date-time in a zone `offset_minutes` east of UTC, its month
/// named and its zone said: "3 April 2024, 14:30 UTC+01:00", with the
/// seconds when they are not zero and "UTC" alone for UTC. An offset
/// past 18 hours, or a moment the shift would overflow, is said in UTC.
pub fn spoken_date_time(micros: i64, offset_minutes: i32) -> String {
    let shifted = micros.checked_add(i64::from(offset_minutes) * 60_000_000);
    let (local, offset) = match shifted {
        Some(local) if offset_minutes.abs() <= MOST_OFFSET => (local, offset_minutes),
        _ => (micros, 0),
    };
    let (days, time) = datetime_from_micros(local);
    let seconds = time / 1_000_000;
    let (hour, minute, second) = (seconds / 3_600, seconds / 60 % 60, seconds % 60);
    let clock = match second {
        0 => format!("{hour:02}:{minute:02}"),
        _ => format!("{hour:02}:{minute:02}:{second:02}"),
    };
    let zone = match offset {
        0 => "UTC".to_owned(),
        _ => {
            let sign = if offset < 0 { '-' } else { '+' };
            let minutes = offset.unsigned_abs();
            format!("UTC{sign}{:02}:{:02}", minutes / 60, minutes % 60)
        }
    };
    format!("{}, {clock} {zone}", spoken_date(days))
}
