// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a fill writes past the cells it starts from.

use std::sync::Arc;

use grid_core::{Decimal, Value};

/// A whole number held in a value, as the series sees it: the number,
/// and how to put a number back into the same kind of value.
fn step_of(value: &Value) -> Option<i128> {
    match value {
        Value::Int(v) | Value::DateTime(v) | Value::Duration(v) => Some(i128::from(*v)),
        Value::Date(v) => Some(i128::from(*v)),
        _ => None,
    }
}

fn rebuild(like: &Value, n: i128) -> Option<Value> {
    Some(match like {
        Value::Int(_) => Value::Int(i64::try_from(n).ok()?),
        Value::DateTime(_) => Value::DateTime(i64::try_from(n).ok()?),
        Value::Duration(_) => Value::Duration(i64::try_from(n).ok()?),
        Value::Date(_) => Value::Date(i32::try_from(n).ok()?),
        _ => return None,
    })
}

/// Text that ends in a number, split there: "Item 7" is ("Item ", 7).
/// The number keeps its digits' count when it had leading zeros.
fn numbered(text: &str) -> Option<(&str, i128, usize)> {
    let digits = text.bytes().rev().take_while(u8::is_ascii_digit).count();
    let (head, tail) = text.split_at(text.len() - digits);
    if digits == 0 || digits > 30 {
        return None;
    }
    Some((head, tail.parse().ok()?, if tail.starts_with('0') { digits } else { 0 }))
}

/// The constant difference between neighbors, when there is one.
fn difference(numbers: &[i128]) -> Option<i128> {
    let step = numbers[1].checked_sub(numbers[0])?;
    numbers.windows(2).all(|pair| pair[1].checked_sub(pair[0]) == Some(step)).then_some(step)
}

/// Continues numbers, dates, date-times and durations that rise or
/// fall by a constant step.
fn arithmetic(seed: &[Value], count: usize) -> Option<Vec<Value>> {
    let last = seed.last()?;
    let numbers: Option<Vec<i128>> = seed
        .iter()
        .map(|value| {
            let same = std::mem::discriminant(value) == std::mem::discriminant(last);
            if same { step_of(value) } else { None }
        })
        .collect();
    let numbers = numbers?;
    let step = difference(&numbers)?;
    let mut at = *numbers.last()?;
    (0..count)
        .map(|_| {
            at = at.checked_add(step)?;
            rebuild(last, at)
        })
        .collect()
}

/// Continues decimals and floats that rise or fall by a constant step.
fn fractional(seed: &[Value], count: usize) -> Option<Vec<Value>> {
    if let Some(Value::Decimal(last)) = seed.last() {
        let scale = seed
            .iter()
            .map(|value| if let Value::Decimal(d) = value { Some(d.scale) } else { None })
            .collect::<Option<Vec<u8>>>()?;
        if scale.iter().any(|s| *s != last.scale) {
            return None;
        }
        let numbers: Vec<i128> = seed
            .iter()
            .filter_map(|value| if let Value::Decimal(d) = value { Some(d.mantissa) } else { None })
            .collect();
        let step = difference(&numbers)?;
        let mut at = last.mantissa;
        return (0..count)
            .map(|_| {
                at = at.checked_add(step)?;
                Some(Value::Decimal(Decimal { mantissa: at, scale: last.scale }))
            })
            .collect();
    }
    let numbers: Vec<f64> = seed
        .iter()
        .map(|value| if let Value::Float(v) = value { Some(*v) } else { None })
        .collect::<Option<_>>()?;
    let first = numbers[0];
    let step = numbers[1] - first;
    // A float step is taken as constant when every neighbor agrees to
    // within rounding; each value is computed from the first, so
    // errors do not add up.
    let steady = numbers.windows(2).all(|pair| {
        let gap = pair[1] - pair[0];
        (gap - step).abs() <= 1e-9 * step.abs().max(1.0)
    });
    if !step.is_finite() || !steady {
        return None;
    }
    let base = numbers.len() - 1;
    Some((1..=count).map(|n| Value::Float(first + step * (base + n) as f64)).collect())
}

/// Continues text that ends in a number rising by a constant step:
/// "Item 1", "Item 2" go on with "Item 3".
fn counted(seed: &[Value], count: usize) -> Option<Vec<Value>> {
    let parts: Vec<(&str, i128, usize)> = seed
        .iter()
        .map(|value| if let Value::Text(text) = value { numbered(text) } else { None })
        .collect::<Option<_>>()?;
    let (head, _, width) = *parts.last()?;
    if parts.iter().any(|(other, ..)| *other != head) {
        return None;
    }
    let numbers: Vec<i128> = parts.iter().map(|(_, n, _)| *n).collect();
    let step = difference(&numbers)?;
    let mut at = *numbers.last()?;
    (0..count)
        .map(|_| {
            at = at.checked_add(step)?;
            if at < 0 {
                return None;
            }
            Some(Value::Text(Arc::from(format!("{head}{at:0width$}"))))
        })
        .collect()
}

/// The values a fill writes after `seed` into `count` more cells.
///
/// Two or more numbers, dates, date-times or durations with a constant
/// step go on with it, and so does text ending in a number. Anything
/// else, a single value, or a series that would overflow its type
/// repeats the seed in order.
pub fn continue_series(seed: &[Value], count: usize) -> Vec<Value> {
    if seed.is_empty() {
        return Vec::new();
    }
    let stepped = if seed.len() < 2 {
        None
    } else {
        arithmetic(seed, count).or_else(|| fractional(seed, count)).or_else(|| counted(seed, count))
    };
    stepped.unwrap_or_else(|| seed.iter().cycle().take(count).cloned().collect())
}
