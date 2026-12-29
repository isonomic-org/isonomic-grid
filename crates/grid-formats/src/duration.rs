// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Decimal seconds in cell text, independent of the clock display.

pub(crate) fn seconds_text(micros: i64) -> String {
    let sign = if micros < 0 { "-" } else { "" };
    let magnitude = micros.unsigned_abs();
    let seconds = magnitude / 1_000_000;
    let fraction = magnitude % 1_000_000;
    if fraction == 0 {
        return format!("{sign}{seconds}");
    }
    let text = format!("{sign}{seconds}.{fraction:06}");
    text.trim_end_matches('0').to_owned()
}

/// Move the decimal point to microseconds and round once, away from
/// zero on ties. Only the first discarded digit affects rounding.
pub(crate) fn parse_seconds(text: &str) -> Option<i64> {
    let negative = text.starts_with('-');
    let unsigned = text.strip_prefix(['-', '+']).unwrap_or(text);
    let (base, exponent) = match unsigned.split_once(['e', 'E']) {
        Some((base, power)) => (base, power.parse::<i32>().ok()?),
        None => (unsigned, 0),
    };
    let (whole, fraction) = base.split_once('.').unwrap_or((base, ""));
    let digits = whole.bytes().chain(fraction.bytes());
    if (whole.is_empty() && fraction.is_empty()) || !digits.clone().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let point = whole.len() as i64 + i64::from(exponent) + 6;
    if point < 0 {
        return Some(0);
    }
    let mut digits = digits.map(|b| u64::from(b - b'0'));
    let places = usize::try_from(point).ok()?;
    let mut total = 0u64;
    for digit in digits.by_ref().take(places) {
        total = total.checked_mul(10)?.checked_add(digit)?;
    }
    let zeros = places.saturating_sub(whole.len() + fraction.len());
    if zeros != 0 && total != 0 {
        total = total.checked_mul(10u64.checked_pow(u32::try_from(zeros).ok()?)?)?;
    }
    if digits.next().is_some_and(|digit| digit >= 5) {
        total = total.checked_add(1)?;
    }
    if negative { 0i64.checked_sub_unsigned(total) } else { i64::try_from(total).ok() }
}
