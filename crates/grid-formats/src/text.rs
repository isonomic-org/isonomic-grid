// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::sync::Arc;

use grid_core::{ColumnSpec, ColumnType, Decimal, Value, fold};

use crate::amount::shown_number;
use crate::date::{date_from_days, datetime_from_micros, days_from_any_date, micros_from_datetime};

/// Cell text that is not a value of the column's type.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParseError {
    /// The column's type.
    pub expected: ColumnType,
    /// The text that did not read as one.
    pub text: String,
}

impl fmt::Display for ParseError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?} is not a valid {:?}", self.text, self.expected)
    }
}

impl std::error::Error for ParseError {}

/// `2026-11-25`. A year outside 0 to 9999 is written with a sign and
/// at least four digits, `-0221-09-04` or `+10000-01-01`, so every
/// date reads back; a year inside it has exactly four digits.
fn parse_date(text: &str) -> Option<i32> {
    let (negative, signed, rest) = match text.as_bytes().first()? {
        b'-' => (true, true, &text[1..]),
        b'+' => (false, true, &text[1..]),
        _ => (false, false, text),
    };
    let mut parts = rest.splitn(3, '-');
    let (year, month, day) = (parts.next()?, parts.next()?, parts.next()?);
    let digits = |part: &str| part.bytes().all(|b| b.is_ascii_digit());
    let year_fits = if signed { (4..=12).contains(&year.len()) } else { year.len() == 4 };
    if !year_fits || month.len() != 2 || day.len() != 2 || !digits(year) {
        return None;
    }
    if !digits(month) || !digits(day) {
        return None;
    }
    let magnitude: i64 = year.parse().ok()?;
    let year = if negative { -magnitude } else { magnitude };
    days_from_any_date(year, month.parse().ok()?, day.parse().ok()?)
}

/// `2026-11-25T14:30`, with optional seconds, fraction and offset.
/// A time with no offset is taken as UTC.
fn parse_datetime(text: &str) -> Option<i64> {
    let (date, rest) = text.split_once(['T', ' '])?;
    let days = parse_date(date)?;
    let (clock, offset) = match rest.find(['Z', 'z', '+', '-']) {
        Some(at) => rest.split_at(at),
        None => (rest, ""),
    };
    let mut parts = clock.splitn(3, ':');
    let hour = parts.next()?.parse().ok()?;
    let minute = parts.next()?.parse().ok()?;
    let (second, micros) = match parts.next() {
        None => (0, 0),
        Some(seconds) => {
            let (whole, fraction) = seconds.split_once('.').unwrap_or((seconds, ""));
            if fraction.len() > 9 || !fraction.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let padded = format!("{fraction:0<6}");
            (whole.parse().ok()?, padded[..6].parse().ok()?)
        }
    };
    let shift = match offset {
        "" | "Z" | "z" => 0,
        other => {
            let sign = if other.starts_with('-') { -1 } else { 1 };
            sign * offset_minutes(&other[1..])?
        }
    };
    micros_from_datetime(days, hour, minute, second, micros)?.checked_sub(shift * 60_000_000)
}

/// Reads a time-zone offset as `hh:mm`, in minutes. Offsets run to 18
/// hours either way and minutes to 59; anything else is not an offset.
fn offset_minutes(text: &str) -> Option<i64> {
    let (hours, minutes) = text.split_once(':')?;
    let digits =
        |part: &str| (1..=2).contains(&part.len()) && part.bytes().all(|b| b.is_ascii_digit());
    if !digits(hours) || !digits(minutes) {
        return None;
    }
    let (hours, minutes) = (hours.parse::<i64>().ok()?, minutes.parse::<i64>().ok()?);
    let total = hours * 60 + minutes;
    (minutes < 60 && total <= 18 * 60).then_some(total)
}

/// Reads a decimal in plain notation. Any scale a [`Decimal`] holds is
/// read (up to 255 places), as long as the digits with the point taken
/// out fit its 128-bit mantissa, so every decimal reads back from the
/// text [`format_value`] writes for it.
fn parse_decimal(text: &str) -> Option<Decimal> {
    let (whole, fraction) = text.split_once('.').unwrap_or((text, ""));
    let scale = u8::try_from(fraction.len()).ok()?;
    if !fraction.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let digits = format!("{whole}{fraction}");
    Some(Decimal { mantissa: digits.parse().ok()?, scale })
}

fn parse_bytes(text: &str) -> Option<Arc<[u8]>> {
    if !text.len().is_multiple_of(2) || !text.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let bytes: Option<Vec<u8>> = (0..text.len())
        .step_by(2)
        .map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok())
        .collect();
    bytes.map(Arc::from)
}

pub(crate) fn choice(spec: &ColumnSpec, label: &str) -> Option<u32> {
    if let Some(index) = spec.choices.iter().position(|known| known == label) {
        return Some(index as u32);
    }
    let wanted = fold(label.trim());
    spec.choices.iter().position(|known| fold(known.trim()) == wanted).map(|index| index as u32)
}

/// Reads labels separated by semicolons as a multiple choice, each
/// option once, in option order. A label that is not an option is
/// refused by name.
fn choices(spec: &ColumnSpec, text: &str) -> Result<Value, ParseError> {
    let mut picked = Vec::new();
    for label in crate::choice_text::parts(text) {
        match choice(spec, &crate::choice_text::decode(label)) {
            Some(index) => picked.push(index),
            None => {
                // An empty part names the whole text, as nothing else does.
                let named = if label.trim().is_empty() { text } else { label.trim() };
                return Err(ParseError { expected: spec.ty, text: named.to_owned() });
            }
        }
    }
    picked.sort_unstable();
    picked.dedup();
    Ok(Value::Choices(picked))
}

/// Reads cell text as a value of the column's type. Empty text is
/// null. A number column also reads its own shown form: under a
/// currency format "$1,234.50" and "(1,234.50)", under a percent
/// format "25%" as 0.25, and thousands separators under any format but
/// the plain one. Another currency's symbol is refused. The column's
/// type parameters set the separators read and the currency's other
/// names ([`crate::NumberStyle`]); the plain form reads first, so
/// "1.234" under `separators=dot-comma` is 1.234, and "1.234,00" or
/// "1234" is a thousand and more.
pub fn parse_value(text: &str, spec: &ColumnSpec) -> Result<Value, ParseError> {
    let trimmed = text.trim();
    // The text as the column's format shows numbers, read as plain.
    let shown = |spec: &ColumnSpec| shown_number(trimmed, spec);
    if trimmed.is_empty() && spec.ty != ColumnType::Text {
        return Ok(Value::Null);
    }
    let value = match spec.ty {
        ColumnType::Text if text.is_empty() => Some(Value::Null),
        ColumnType::Text => Some(Value::text(text)),
        ColumnType::Json => {
            crate::opaque::is_json(trimmed).then(|| Value::Json(Arc::from(trimmed)))
        }
        ColumnType::Custom => Some(Value::Custom(Arc::from(trimmed))),
        ColumnType::Bool => match fold(trimmed).as_str() {
            "true" | "yes" | "1" => Some(Value::Bool(true)),
            "false" | "no" | "0" => Some(Value::Bool(false)),
            _ => None,
        },
        ColumnType::Int => {
            // A shown whole number may carry zero decimal places: "$5.00".
            let whole = |text: String| match text.split_once('.') {
                Some((whole, zeros)) if zeros.bytes().all(|b| b == b'0') => whole.parse().ok(),
                Some(_) => None,
                None => text.parse().ok(),
            };
            trimmed.parse().ok().or_else(|| whole(shown(spec)?)).map(Value::Int)
        }
        ColumnType::Float => {
            trimmed.parse().ok().or_else(|| shown(spec)?.parse().ok()).map(Value::Float)
        }
        ColumnType::Decimal => {
            parse_decimal(trimmed).or_else(|| parse_decimal(&shown(spec)?)).map(Value::Decimal)
        }
        ColumnType::Date => parse_date(trimmed).map(Value::Date),
        ColumnType::DateTime => parse_datetime(trimmed).map(Value::DateTime),
        ColumnType::Duration => crate::zone::parse_clock(trimmed)
            .or_else(|| crate::duration::parse_seconds(trimmed))
            .map(Value::Duration),
        ColumnType::Choice => choice(spec, text).map(Value::Choice),
        ColumnType::Choices => return choices(spec, text),
        ColumnType::Ref => trimmed.parse().ok().map(Value::Ref),
        ColumnType::Bytes => parse_bytes(trimmed).map(Value::Bytes),
        // A type this version does not know is read as text.
        _ => Some(Value::text(text)),
    };
    value.ok_or_else(|| ParseError { expected: spec.ty, text: text.to_owned() })
}

fn date_text(days: i32) -> String {
    let (year, month, day) = date_from_days(days);
    if (0..=9999).contains(&year) {
        format!("{year:04}-{month:02}-{day:02}")
    } else {
        let sign = if year < 0 { '-' } else { '+' };
        format!("{sign}{:04}-{month:02}-{day:02}", year.unsigned_abs())
    }
}

/// The text form of a value, which [`parse_value`] reads back.
pub fn format_value(value: &Value, spec: &ColumnSpec) -> String {
    let label = |index: &u32| {
        spec.choices.get(*index as usize).cloned().unwrap_or_else(|| index.to_string())
    };
    match value {
        Value::Null => String::new(),
        Value::Bool(v) => v.to_string(),
        Value::Int(v) => v.to_string(),
        Value::Float(v) => v.to_string(),
        Value::Decimal(v) if v.scale == 0 => v.mantissa.to_string(),
        Value::Decimal(v) => {
            let scale = usize::from(v.scale);
            let digits = format!("{:0>width$}", v.mantissa.unsigned_abs(), width = scale + 1);
            let sign = if v.mantissa < 0 { "-" } else { "" };
            format!("{sign}{}.{}", &digits[..digits.len() - scale], &digits[digits.len() - scale..])
        }
        Value::Text(v) | Value::Json(v) | Value::Custom(v) => v.to_string(),
        Value::Date(v) => date_text(*v),
        Value::DateTime(v) => {
            let (days, rest) = datetime_from_micros(*v);
            let seconds = rest / 1_000_000;
            let fraction = match rest % 1_000_000 {
                0 => String::new(),
                micros => format!(".{micros:06}"),
            };
            let (h, m, s) = (seconds / 3_600, seconds / 60 % 60, seconds % 60);
            format!("{}T{h:02}:{m:02}:{s:02}{fraction}Z", date_text(days))
        }
        Value::Duration(v) => crate::duration::seconds_text(*v),
        Value::Choice(v) => label(v),
        Value::Choices(v) => {
            let encoded = v.iter().map(|i| crate::choice_text::encode(&label(i)));
            encoded.collect::<Vec<_>>().join(";")
        }
        Value::Ref(v) => v.to_string(),
        Value::Bytes(v) => v.iter().map(|byte| format!("{byte:02x}")).collect(),
    }
}
