// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_core::{ColumnSpec, Decimal, Format, Value};

use crate::format_value;

/// What a choice whose option is gone shows.
pub const UNKNOWN_OPTION: &str = "Unknown option";

/// The most decimal places a format shows.
const MAX_DECIMALS: u8 = 28;

/// A number cut to a fixed count of decimal places: whether it is
/// below zero, the digits before the point and the digits after it.
type Fixed = (bool, String, String);

fn power(exponent: u32) -> Option<u128> {
    10u128.checked_pow(exponent)
}

/// Rounds half away from zero, exactly. `shift` moves the point right
/// (2 for a percentage). `None` when the shifted value does not fit.
fn fixed_decimal(value: Decimal, decimals: u8, shift: u8) -> Option<Fixed> {
    let mut digits = value.mantissa.unsigned_abs();
    let mut scale = u32::from(value.scale);
    let shift = u32::from(shift);
    if scale >= shift {
        scale -= shift;
    } else {
        // Moving the point past the last digit appends zeros, written
        // out when the product would not fit.
        let zeros = shift - scale;
        match power(zeros).and_then(|factor| digits.checked_mul(factor)) {
            Some(product) => digits = product,
            None => {
                let whole = format!("{digits}{}", "0".repeat(zeros as usize));
                let fraction = "0".repeat(usize::from(decimals));
                return Some((value.mantissa < 0, whole, fraction));
            }
        }
        scale = 0;
    }
    let decimals = u32::from(decimals);
    if scale > decimals {
        // Dropping more places than the widest number has leaves zero.
        digits = match power(scale - decimals) {
            Some(divisor) => {
                let (whole, rest) = (digits / divisor, digits % divisor);
                whole + u128::from(rest >= divisor - rest)
            }
            None => 0,
        };
        scale = decimals;
    }
    let text = format!("{digits:0>width$}", width = scale as usize + 1);
    let (whole, fraction) = text.split_at(text.len() - scale as usize);
    let fraction = format!("{fraction:0<width$}", width = decimals as usize);
    Some((value.mantissa < 0 && digits != 0, whole.to_owned(), fraction))
}

/// Rounds from the binary value; an exact tie goes to the even digit.
fn fixed_float(value: f64, decimals: u8, shift: u8) -> Option<Fixed> {
    if !value.is_finite() {
        return None;
    }
    let scaled = value * 10f64.powi(i32::from(shift));
    if !scaled.is_finite() {
        // Too large to scale as a float: shift the point in its digits.
        let text = format!("{:.0}{}", value.abs(), "0".repeat(usize::from(shift)));
        return Some((value < 0.0, text, "0".repeat(usize::from(decimals))));
    }
    let value = scaled;
    let text = format!("{:.*}", usize::from(decimals), value.abs());
    let (whole, fraction) = text.split_once('.').unwrap_or((&text, ""));
    let nonzero = text.bytes().any(|byte| byte.is_ascii_digit() && byte != b'0');
    Some((value < 0.0 && nonzero, whole.to_owned(), fraction.to_owned()))
}

fn fixed(value: &Value, decimals: u8, shift: u8) -> Option<Fixed> {
    let decimals = decimals.min(MAX_DECIMALS);
    match value {
        Value::Int(v) => {
            fixed_decimal(Decimal { mantissa: i128::from(*v), scale: 0 }, decimals, shift)
        }
        Value::Decimal(v) => fixed_decimal(*v, decimals, shift),
        Value::Float(v) => fixed_float(*v, decimals, shift),
        _ => None,
    }
}

fn grouped(whole: &str) -> String {
    let mut out = String::with_capacity(whole.len() + whole.len() / 3);
    for (index, digit) in whole.chars().enumerate() {
        if index > 0 && (whole.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    out
}

fn join(sign: bool, before: &str, whole: &str, fraction: &str, after: &str) -> String {
    let sign = if sign { "-" } else { "" };
    let point = if fraction.is_empty() { "" } else { "." };
    format!("{sign}{before}{whole}{point}{fraction}{after}")
}

/// The text a cell shows: the column's format applied to its number.
/// Integers and decimals are rounded exactly, half away from zero.
/// A float is rounded from its binary value, and an exact tie goes to
/// the even digit: 0.125 at two places shows "0.12", and 2.675, held
/// as a little less, shows "2.67". A column that needs decimal
/// rounding holds decimals.
/// A duration shows on a clock (`1:02:03.5`), JSON on one line and
/// bytes as a short hex prefix and their size (`0a1b…, 4 KB`). Another value the format
/// does not cover (text, a date, not-a-number, an infinity) shows its
/// plain form, and null shows nothing.
pub fn display_value(value: &Value, spec: &ColumnSpec) -> String {
    let shown = match &spec.format {
        Format::Plain => None,
        Format::Number { decimals, grouped: group } => {
            fixed(value, *decimals, 0).map(|(sign, whole, fraction)| {
                let whole = if *group { grouped(&whole) } else { whole };
                join(sign, "", &whole, &fraction, "")
            })
        }
        Format::Currency { symbol, decimals } => fixed(value, *decimals, 0)
            .map(|(sign, whole, fraction)| join(sign, symbol, &grouped(&whole), &fraction, "")),
        Format::Percent { decimals } => fixed(value, *decimals, 2)
            .map(|(sign, whole, fraction)| join(sign, "", &grouped(&whole), &fraction, "%")),
    };
    shown.unwrap_or_else(|| match value {
        // A duration shows on a clock; its plain form is in seconds.
        Value::Duration(micros) => crate::zone::duration_text(*micros),
        Value::Choice(index) => label(spec, *index),
        // The labels in option order, as a list is read aloud.
        Value::Choices(indices) => {
            indices.iter().map(|index| label(spec, *index)).collect::<Vec<_>>().join(", ")
        }
        // JSON on one line, bytes as a short prefix and their size.
        Value::Json(text) => crate::opaque::compact_json(text),
        Value::Bytes(bytes) => crate::opaque::display_bytes(bytes),
        _ => format_value(value, spec),
    })
}

/// The label a choice shows; an index past the options shows as an
/// unknown option.
fn label(spec: &ColumnSpec, index: u32) -> String {
    let known = usize::try_from(index).ok().and_then(|at| spec.choices.get(at));
    known.cloned().unwrap_or_else(|| UNKNOWN_OPTION.to_owned())
}
