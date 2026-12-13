// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Date-times in a view's zone, and durations on a clock.

use grid_core::{ColumnSpec, ColumnType, Value};

use crate::{ParseError, display_value, format_value, parse_value};

/// The largest offset from UTC a view's zone may have, in minutes.
const MOST_OFFSET: i32 = 18 * 60;

fn offset_text(minutes: i32) -> String {
    let sign = if minutes < 0 { '-' } else { '+' };
    let minutes = minutes.unsigned_abs();
    format!("{sign}{:02}:{:02}", minutes / 60, minutes % 60)
}

/// A date-time's plain text in a zone `offset_minutes` east of UTC,
/// with the offset written, which [`parse_value`] reads back to the
/// same moment. Zero writes UTC with `Z`, as [`format_value`] does; an
/// offset beyond 18 hours, or a moment the shift would overflow, is
/// written in UTC too. Every other value is written as
/// [`format_value`] writes it.
pub fn format_in(value: &Value, spec: &ColumnSpec, offset_minutes: i32) -> String {
    let Value::DateTime(micros) = value else { return format_value(value, spec) };
    let shifted = micros.checked_add(i64::from(offset_minutes) * 60_000_000);
    match shifted {
        Some(local) if offset_minutes != 0 && offset_minutes.abs() <= MOST_OFFSET => {
            let utc = format_value(&Value::DateTime(local), spec);
            let clock = utc.strip_suffix('Z').unwrap_or(&utc);
            format!("{clock}{}", offset_text(offset_minutes))
        }
        _ => format_value(value, spec),
    }
}

/// The text a cell shows in a view whose zone is `offset_minutes`
/// east of UTC: a date-time as [`format_in`] writes it, anything else
/// as [`display_value`] shows it.
pub fn display_in(value: &Value, spec: &ColumnSpec, offset_minutes: i32) -> String {
    match value {
        Value::DateTime(_) => format_in(value, spec, offset_minutes),
        _ => display_value(value, spec),
    }
}

/// Reads cell text in a view whose zone is `offset_minutes` east of
/// UTC: a date-time typed without an offset is that zone's local time,
/// not UTC; one with an offset or `Z` is read as written. Everything
/// else reads as [`parse_value`] reads it. The zone is a fixed offset,
/// so no local time falls in a daylight-saving gap or overlap.
pub fn parse_in(text: &str, spec: &ColumnSpec, offset_minutes: i32) -> Result<Value, ParseError> {
    let trimmed = text.trim();
    let zoneless = trimmed
        .split_once(['T', ' '])
        .is_some_and(|(_, clock)| !clock.contains(['Z', 'z', '+', '-']));
    if spec.ty == ColumnType::DateTime
        && zoneless
        && offset_minutes != 0
        && offset_minutes.abs() <= MOST_OFFSET
    {
        let zoned = format!("{trimmed}{}", offset_text(offset_minutes));
        return parse_value(&zoned, spec)
            .map_err(|_| ParseError { expected: spec.ty, text: text.to_owned() });
    }
    parse_value(text, spec)
}

/// A duration on a clock: hours, minutes and seconds, `1:02:03`, with
/// the fraction of a second when there is one (`0:00:01.5`) and a minus
/// before a negative one. Hours run past 24; every duration fits.
pub fn duration_text(micros: i64) -> String {
    let sign = if micros < 0 { "-" } else { "" };
    let total = micros.unsigned_abs();
    let (seconds, fraction) = (total / 1_000_000, total % 1_000_000);
    let (hours, minutes, seconds) = (seconds / 3_600, seconds / 60 % 60, seconds % 60);
    let fraction = match fraction {
        0 => String::new(),
        part => {
            let digits = format!("{part:06}");
            format!(".{}", digits.trim_end_matches('0'))
        }
    };
    format!("{sign}{hours}:{minutes:02}:{seconds:02}{fraction}")
}

/// Reads `h:mm` or `h:mm:ss` with an optional fraction of a second
/// and sign, as [`duration_text`] writes it, in microseconds.
pub(crate) fn parse_clock(text: &str) -> Option<i64> {
    let (negative, rest) = match text.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, text),
    };
    let mut parts = rest.split(':');
    let (hours, minutes, seconds) = (parts.next()?, parts.next()?, parts.next());
    if parts.next().is_some() {
        return None;
    }
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    if !digits(hours) || minutes.len() != 2 || !digits(minutes) {
        return None;
    }
    let (whole, fraction) = match seconds {
        None => ("00", ""),
        Some(seconds) => seconds.split_once('.').unwrap_or((seconds, "")),
    };
    if whole.len() != 2 || !digits(whole) || fraction.len() > 6 {
        return None;
    }
    if !fraction.is_empty() && !digits(fraction) {
        return None;
    }
    let (minutes, whole): (u64, u64) = (minutes.parse().ok()?, whole.parse().ok()?);
    if minutes > 59 || whole > 59 {
        return None;
    }
    let micros = format!("{fraction:0<6}").parse::<u64>().ok()?;
    let total = u64::try_from(hours.parse::<u128>().ok()?.checked_mul(3_600_000_000)?).ok()?;
    let total = total.checked_add((minutes * 60 + whole) * 1_000_000 + micros)?;
    if negative { 0i64.checked_sub_unsigned(total) } else { i64::try_from(total).ok() }
}
