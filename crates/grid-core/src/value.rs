// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::cmp::Ordering;
use std::sync::Arc;

use serde::{Deserialize, Serialize};

/// A fixed-point number: `mantissa / 10^scale`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Decimal {
    /// The digits, as an integer.
    pub mantissa: i128,
    /// How many of the digits come after the decimal point.
    pub scale: u8,
}

impl Decimal {
    /// The nearest float.
    pub fn to_f64(self) -> f64 {
        self.mantissa as f64 / 10f64.powi(i32::from(self.scale))
    }

    /// Orders two decimals by their exact value, whatever their
    /// scales: 1.5 and 1.50 are equal.
    pub fn compare(self, other: Self) -> Ordering {
        let signs = self.mantissa.signum().cmp(&other.mantissa.signum());
        if signs != Ordering::Equal || self.mantissa == 0 {
            return signs;
        }
        // Same sign, neither zero. Bring the coarser one to the finer
        // scale; if that leaves the range, it is the larger magnitude.
        let raise =
            |mantissa: i128, by: u8| (0..by).try_fold(mantissa, |value, _| value.checked_mul(10));
        let magnitudes = if self.scale <= other.scale {
            match raise(self.mantissa, other.scale - self.scale) {
                Some(mine) => mine.unsigned_abs().cmp(&other.mantissa.unsigned_abs()),
                None => Ordering::Greater,
            }
        } else {
            match raise(other.mantissa, self.scale - other.scale) {
                Some(theirs) => self.mantissa.unsigned_abs().cmp(&theirs.unsigned_abs()),
                None => Ordering::Less,
            }
        };
        if self.mantissa < 0 { magnitudes.reverse() } else { magnitudes }
    }
}

/// One cell's value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Value {
    /// No value. Sorts last in both directions; aggregates skip it.
    Null,
    /// True or false.
    Bool(bool),
    /// A 64-bit signed integer.
    Int(i64),
    /// A 64-bit float. Not-a-number sorts after every number and
    /// before null.
    Float(f64),
    /// An exact decimal.
    Decimal(Decimal),
    /// Text. Build it with [`Value::text`].
    Text(Arc<str>),
    /// Days since 1970-01-01.
    Date(i32),
    /// Microseconds since 1970-01-01T00:00:00Z. Always UTC.
    DateTime(i64),
    /// Microseconds.
    Duration(i64),
    /// An index into the column's choices.
    Choice(u32),
    /// Indices into the column's choices.
    Choices(Vec<u32>),
    /// A reference to a row in another table.
    Ref(u64),
    /// A JSON document, as text.
    Json(Arc<str>),
    /// Raw bytes.
    Bytes(Arc<[u8]>),
    /// A value of a host-defined type, in its text form.
    Custom(Arc<str>),
}

impl Value {
    /// A text value.
    pub fn text(text: &str) -> Self {
        Self::Text(Arc::from(text))
    }

    /// Whether this is [`Value::Null`].
    pub fn is_null(&self) -> bool {
        matches!(self, Self::Null)
    }

    /// Whether two values are the same group key. Unlike `==`, this
    /// holds between two not-a-numbers, which share one group.
    pub fn same_key(&self, other: &Self) -> bool {
        self == other || (self.class() == 1 && other.class() == 1)
    }

    /// Whether two group paths name the same group.
    pub fn same_path(a: &[Self], b: &[Self]) -> bool {
        a.len() == b.len() && a.iter().zip(b).all(|(x, y)| x.same_key(y))
    }

    /// The value as a number, for numeric types.
    pub fn as_f64(&self) -> Option<f64> {
        match self {
            Self::Int(v) | Self::DateTime(v) | Self::Duration(v) => Some(*v as f64),
            Self::Float(v) => Some(*v),
            Self::Decimal(v) => Some(v.to_f64()),
            Self::Date(v) => Some(f64::from(*v)),
            Self::Choice(v) => Some(f64::from(*v)),
            Self::Bool(v) => Some(f64::from(u8::from(*v))),
            _ => None,
        }
    }

    /// The exact whole number a value holds: integers, dates,
    /// date-times, durations, choices, booleans and references (read
    /// as unsigned). Floats and decimals have none.
    pub fn as_whole(&self) -> Option<i128> {
        match self {
            Self::Int(v) | Self::DateTime(v) | Self::Duration(v) => Some(i128::from(*v)),
            Self::Ref(v) => Some(i128::from(*v)),
            Self::Date(v) => Some(i128::from(*v)),
            Self::Choice(v) => Some(i128::from(*v)),
            Self::Bool(v) => Some(i128::from(*v)),
            _ => None,
        }
    }

    /// The text of a text, JSON or custom value.
    pub fn as_str(&self) -> Option<&str> {
        match self {
            Self::Text(v) | Self::Json(v) | Self::Custom(v) => Some(v),
            _ => None,
        }
    }

    /// Where a value falls among the three sort classes: ordinary
    /// values, then not-a-number, then null.
    pub fn class(&self) -> u8 {
        match self {
            Self::Null => 2,
            Self::Float(v) if v.is_nan() => 1,
            _ => 0,
        }
    }
}

/// Orders two values the way every executor must: by class first
/// (values, not-a-number, null), numbers by magnitude across numeric
/// types, text by folded form then by bytes. Integers, dates,
/// date-times, durations, choices and references compare exactly with
/// one another and with floats, as the filters compare them;
/// references are unsigned. Decimals compare exactly with decimals and
/// integers only: against a date, date-time, duration or choice a
/// decimal goes through a float, and against a reference it is not
/// ordered (equal).
pub fn compare(a: &Value, b: &Value) -> Ordering {
    let classes = a.class().cmp(&b.class());
    if classes != Ordering::Equal || a.class() != 0 {
        return classes;
    }
    match (a, b) {
        (Value::Int(x), Value::Int(y))
        | (Value::DateTime(x), Value::DateTime(y))
        | (Value::Duration(x), Value::Duration(y)) => x.cmp(y),
        (Value::Date(x), Value::Date(y)) => x.cmp(y),
        (Value::Choice(x), Value::Choice(y)) => x.cmp(y),
        (Value::Ref(x), Value::Ref(y)) => x.cmp(y),
        (Value::Bool(x), Value::Bool(y)) => x.cmp(y),
        (Value::Decimal(x), Value::Decimal(y)) => x.compare(*y),
        (Value::Decimal(x), Value::Int(y)) => {
            x.compare(Decimal { mantissa: i128::from(*y), scale: 0 })
        }
        (Value::Int(x), Value::Decimal(y)) => {
            Decimal { mantissa: i128::from(*x), scale: 0 }.compare(*y)
        }
        (x, y) if x.as_whole().is_some() && y.as_whole().is_some() => {
            x.as_whole().cmp(&y.as_whole())
        }
        (Value::Float(x), other) | (other, Value::Float(x))
            if !matches!(other, Value::Float(_)) && other.as_whole().is_some() =>
        {
            let ordering = compare_whole_float(other.as_whole().unwrap_or(0), *x);
            if matches!(a, Value::Float(_)) { ordering.reverse() } else { ordering }
        }
        (Value::Text(x), Value::Text(y)) => fold(x).cmp(&fold(y)).then_with(|| x.cmp(y)),
        (Value::Choices(x), Value::Choices(y)) => x.cmp(y),
        (Value::Bytes(x), Value::Bytes(y)) => x.cmp(y),
        _ => match (a.as_f64(), b.as_f64()) {
            (Some(x), Some(y)) => x.partial_cmp(&y).unwrap_or(Ordering::Equal),
            _ => match (a.as_str(), b.as_str()) {
                (Some(x), Some(y)) => x.cmp(y),
                (Some(_), None) => Ordering::Greater,
                (None, Some(_)) => Ordering::Less,
                (None, None) => Ordering::Equal,
            },
        },
    }
}

/// Orders a whole number against a float exactly, with no rounding
/// of either: not-a-number lies above every number, and the
/// infinities beyond every whole number.
pub fn compare_whole_float(whole: i128, float: f64) -> Ordering {
    // 2^127: every float at or past it, either way, is beyond `i128`.
    const BOUND: f64 = (1u128 << 127) as f64;
    if float.is_nan() || float >= BOUND {
        return Ordering::Less;
    }
    if float < -BOUND {
        return Ordering::Greater;
    }
    let truncated = float.trunc();
    // A float's integer part within the bound is a whole number that
    // `i128` holds exactly.
    whole.cmp(&(truncated as i128)).then_with(|| {
        if float > truncated {
            Ordering::Less
        } else if float < truncated {
            Ordering::Greater
        } else {
            Ordering::Equal
        }
    })
}

/// Text folded for search and for sort keys: lower case, with the
/// common Latin accents removed.
pub fn fold(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars().flat_map(char::to_lowercase) {
        out.push(match ch {
            'à'..='å' | 'ā' | 'ă' | 'ą' => 'a',
            'ç' | 'ć' | 'č' => 'c',
            'è'..='ë' | 'ē' | 'ę' | 'ě' => 'e',
            'ì'..='ï' | 'ī' | 'į' => 'i',
            'ñ' | 'ń' | 'ň' => 'n',
            'ò'..='ö' | 'ø' | 'ō' | 'ő' => 'o',
            'ù'..='ü' | 'ū' | 'ů' | 'ű' => 'u',
            'ý' | 'ÿ' => 'y',
            'š' | 'ś' => 's',
            'ž' | 'ź' | 'ż' => 'z',
            // Combining accents left by decomposed input.
            '\u{300}'..='\u{36f}' => continue,
            other => other,
        });
    }
    out
}
