// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Times of day: a time without a date, held as a duration since
//! midnight, from `00:00` up to but not including `24:00`.

use grid_core::{ColumnSpec, Value};

use crate::{ParseError, display_value, format_value};

/// The ID of the built-in type of times of day: a duration column
/// whose `type_name` is this holds times since midnight.
pub const TIME_OF_DAY_TYPE: &str = "time-of-day";

/// A day in microseconds.
const DAY: i64 = 24 * 3_600_000_000;

fn clock(micros: i64, seconds_always: bool) -> String {
    let (seconds, fraction) = (micros / 1_000_000, micros % 1_000_000);
    let (hours, minutes, seconds) = (seconds / 3_600, seconds / 60 % 60, seconds % 60);
    let mut text = format!("{hours:02}:{minutes:02}");
    if seconds_always || seconds != 0 || fraction != 0 {
        text.push_str(&format!(":{seconds:02}"));
    }
    if fraction != 0 {
        let digits = format!("{fraction:06}");
        text.push('.');
        text.push_str(digits.trim_end_matches('0'));
    }
    text
}

/// A time of day's plain text, `09:30:00` (with a fraction of a second
/// when there is one), which [`parse_time_of_day`] reads back. A
/// duration outside one day is written as a duration.
pub fn format_time_of_day(value: &Value, spec: &ColumnSpec) -> String {
    match value {
        Value::Duration(micros) if (0..DAY).contains(micros) => clock(*micros, true),
        _ => format_value(value, spec),
    }
}

/// The text a time of day shows: `09:30`, with seconds only when there
/// are some. A duration outside one day shows as a duration.
pub fn display_time_of_day(value: &Value, spec: &ColumnSpec) -> String {
    match value {
        Value::Duration(micros) if (0..DAY).contains(micros) => clock(*micros, false),
        _ => display_value(value, spec),
    }
}

/// Reads a time of day: `h:mm`, `h:mm:ss` or with a fraction of a
/// second, on a 24-hour clock, or with `am` or `pm` after it on a
/// 12-hour one (`9:30 pm`, `12:00 am` is midnight). Empty text is
/// null; a time of 24 hours or more, or a 12-hour time past 12, is
/// refused.
pub fn parse_time_of_day(text: &str, spec: &ColumnSpec) -> Result<Value, ParseError> {
    let refused = || ParseError { expected: spec.ty, text: text.chars().take(80).collect() };
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(Value::Null);
    }
    let lower = trimmed.to_ascii_lowercase();
    let (clock_text, half) = match (lower.strip_suffix("am"), lower.strip_suffix("pm")) {
        (Some(rest), _) => (rest.trim_end(), Some(0)),
        (_, Some(rest)) => (rest.trim_end(), Some(12)),
        _ => (lower.as_str(), None),
    };
    if clock_text.starts_with('-') {
        return Err(refused());
    }
    let micros = crate::zone::parse_clock(clock_text).ok_or_else(refused)?;
    let micros = match half {
        None => micros,
        Some(add) => {
            let hours = micros / 3_600_000_000;
            if !(1..=12).contains(&hours) {
                return Err(refused());
            }
            // 12 am is midnight and 12 pm noon.
            micros + (hours % 12 - hours) * 3_600_000_000 + add * 3_600_000_000
        }
    };
    if (0..DAY).contains(&micros) { Ok(Value::Duration(micros)) } else { Err(refused()) }
}

#[cfg(test)]
mod tests {
    use grid_core::{ColumnSpec, ColumnType, Value};

    use super::{display_time_of_day, format_time_of_day, parse_time_of_day};

    const HOUR: i64 = 3_600_000_000;

    #[test]
    fn times_read_show_and_round_trip() {
        let spec = ColumnSpec::new("t", "T", ColumnType::Duration);
        let read = |text: &str| parse_time_of_day(text, &spec);
        assert_eq!(read("9:30"), Ok(Value::Duration(9 * HOUR + HOUR / 2)));
        assert_eq!(read("09:30:15.25"), Ok(Value::Duration(9 * HOUR + 1_815_250_000)));
        assert_eq!(read("9:30 PM"), Ok(Value::Duration(21 * HOUR + HOUR / 2)));
        assert_eq!(read("12:00am"), Ok(Value::Duration(0)));
        assert_eq!(read("12:00 pm"), Ok(Value::Duration(12 * HOUR)));
        assert_eq!(read("23:59:59.999999"), Ok(Value::Duration(24 * HOUR - 1)));
        assert_eq!(read(" "), Ok(Value::Null));
        for refused in ["24:00", "25:00", "-1:00", "13:00 pm", "0:30 am", "9", "nine", "9:60"] {
            assert!(read(refused).is_err(), "{refused}");
        }
        let shown = |micros: i64| display_time_of_day(&Value::Duration(micros), &spec);
        assert_eq!(shown(9 * HOUR + HOUR / 2), "09:30");
        assert_eq!(shown(9 * HOUR + 1_815_250_000), "09:30:15.25");
        assert_eq!(shown(0), "00:00");
        // A duration outside one day shows as a duration.
        assert_eq!(shown(25 * HOUR), "25:00:00");
        assert_eq!(shown(-HOUR), "-1:00:00");
        assert_eq!(display_time_of_day(&Value::Null, &spec), "");
        for micros in (0..24 * HOUR).step_by(7_777_777_777) {
            let text = format_time_of_day(&Value::Duration(micros), &spec);
            assert_eq!(read(&text), Ok(Value::Duration(micros)), "{text}");
        }
    }
}
