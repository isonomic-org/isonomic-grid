// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::sync::Arc;

use grid_core::Value;

/// An integer series: the values, and how to make one from an integer.
type Make = fn(i64) -> Option<Value>;

fn integers(seed: &[Value]) -> Option<(Vec<i64>, Make)> {
    let make: Make = match seed.first()? {
        Value::Int(_) => |v| Some(Value::Int(v)),
        Value::Date(_) => |v| i32::try_from(v).ok().map(Value::Date),
        Value::DateTime(_) => |v| Some(Value::DateTime(v)),
        Value::Duration(_) => |v| Some(Value::Duration(v)),
        _ => return None,
    };
    let values = seed.iter().map(|value| match value {
        Value::Int(v) | Value::DateTime(v) | Value::Duration(v) => Some(*v),
        Value::Date(v) => Some(i64::from(*v)),
        _ => None,
    });
    let values: Option<Vec<i64>> = values.collect();
    let values = values?;
    // Every seed must be the same variant as the first.
    let same = seed.iter().all(|v| std::mem::discriminant(v) == std::mem::discriminant(&seed[0]));
    same.then_some((values, make))
}

/// The step of an arithmetic series, if the seed is one.
fn step(values: &[i64]) -> Option<i64> {
    let step = values[1].checked_sub(values[0])?;
    let constant = values.windows(2).all(|pair| pair[1].checked_sub(pair[0]) == Some(step));
    constant.then_some(step)
}

fn continue_integers(values: &[i64], count: usize, make: Make) -> Option<Vec<Value>> {
    let step = step(values)?;
    let mut at = *values.last()?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        at = at.checked_add(step)?;
        out.push(make(at)?);
    }
    Some(out)
}

fn continue_floats(seed: &[Value], count: usize) -> Option<Vec<Value>> {
    let values: Option<Vec<f64>> = seed
        .iter()
        .map(|value| match value {
            Value::Float(v) if v.is_finite() => Some(*v),
            _ => None,
        })
        .collect();
    let values = values?;
    let step = values[1] - values[0];
    let close = |a: f64, b: f64| (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0);
    if !values.windows(2).all(|pair| close(pair[1] - pair[0], step)) {
        return None;
    }
    // Multiply rather than add, so rounding does not build up.
    let last = *values.last()?;
    Some((1..=count).map(|i| Value::Float(last + step * i as f64)).collect())
}

/// Text ending in digits: what comes before them, the number and how
/// many digits it was written with.
fn numbered(text: &str) -> Option<(&str, i64, usize)> {
    let digits = text.bytes().rev().take_while(u8::is_ascii_digit).count();
    if digits == 0 || digits > 18 {
        return None;
    }
    let (head, tail) = text.split_at(text.len() - digits);
    Some((head, tail.parse().ok()?, digits))
}

fn continue_text(seed: &[Value], count: usize) -> Option<Vec<Value>> {
    let parts: Option<Vec<(&str, i64, usize)>> =
        seed.iter().map(|value| numbered(value.as_str()?)).collect();
    let parts = parts?;
    let head = parts[0].0;
    if parts.iter().any(|part| part.0 != head) || !matches!(seed[0], Value::Text(_)) {
        return None;
    }
    let numbers: Vec<i64> = parts.iter().map(|part| part.1).collect();
    let step = step(&numbers)?;
    let width = parts.last()?.2;
    let mut at = *numbers.last()?;
    let mut out = Vec::with_capacity(count);
    for _ in 0..count {
        at = at.checked_add(step).filter(|n| *n >= 0)?;
        out.push(Value::Text(Arc::from(format!("{head}{at:0width$}"))));
    }
    Some(out)
}

/// The values a fill handle writes into `count` cells after the seed
/// cells it was dragged from.
///
/// Two or more seeds a constant step apart continue the series:
/// integers, floats, dates, date-times, durations, and text ending in
/// a number with the same text before it ("item 2", "item 4" gives
/// "item 6"), keeping zero padding. Anything else, a single seed
/// included, repeats the seeds in turn. A series that would overflow
/// repeats as well. An empty seed fills with nulls.
pub fn fill_series(seed: &[Value], count: usize) -> Vec<Value> {
    if seed.is_empty() {
        return vec![Value::Null; count];
    }
    if seed.len() >= 2 {
        let series = match integers(seed) {
            Some((values, make)) => continue_integers(&values, count, make),
            None => continue_floats(seed, count).or_else(|| continue_text(seed, count)),
        };
        if let Some(series) = series {
            return series;
        }
    }
    seed.iter().cycle().take(count).cloned().collect()
}
