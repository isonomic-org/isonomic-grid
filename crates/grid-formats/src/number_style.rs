// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! How a number column writes and reads its shown numbers: the
//! thousands and decimal separators, how a negative amount is written,
//! and where and how a currency is named. A column sets them as type
//! parameters ([`crate::type_params`]); without them numbers show as
//! `-$1,234.50`.

use std::borrow::Cow;

use grid_core::{ColumnSpec, Format};

use crate::{type_id, type_param};

/// The built-in currency type: a number column (integer, number or
/// decimal) shown as an amount of money. Its parameters: `code`, the
/// currency's three-letter code, `decimals`, and the style's.
pub const CURRENCY_TYPE: &str = "currency";
/// The built-in percent type: a number column shown times one hundred
/// with a percent sign. Its parameters: `decimals`, and the style's.
pub const PERCENT_TYPE: &str = "percent";

/// The most decimal places a type parameter sets.
const MAX_PARAM_DECIMALS: u8 = 12;

/// How a negative number is written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Negative {
    /// With a minus sign first: `-$5.00`. The type parameter
    /// `negative=minus`.
    #[default]
    Minus,
    /// In parentheses: `($5.00)`. The type parameter `negative=parens`.
    Parentheses,
}

/// How a currency is named beside its amount.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CurrencyShow {
    /// By its symbol: `€5.00`. The type parameter `show=symbol`.
    #[default]
    Symbol,
    /// By its code: `EUR 5.00`. The type parameter `show=code`.
    Code,
    /// By its name, after the amount: `5.00 euros`. The type parameter
    /// `show=name`.
    Name,
}

/// How a column writes its shown numbers.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct NumberStyle {
    /// Between each three digits of the whole part, or none.
    pub group: Option<char>,
    /// Before the fraction.
    pub decimal: char,
    /// How a negative number is written.
    pub negative: Negative,
    /// Whether the currency comes after the amount (`5.00 €`).
    pub after: bool,
    /// How the currency is named.
    pub show: CurrencyShow,
    /// The currency's three-letter code, when the column gives one.
    pub code: Option<String>,
}

impl Default for NumberStyle {
    fn default() -> Self {
        Self {
            group: Some(','),
            decimal: '.',
            negative: Negative::Minus,
            after: false,
            show: CurrencyShow::Symbol,
            code: None,
        }
    }
}

/// The separators a `separators` parameter names: thousands, then
/// decimal.
const SEPARATORS: [(&str, Option<char>, char); 6] = [
    ("comma-dot", Some(','), '.'),
    ("dot-comma", Some('.'), ','),
    ("space-comma", Some(' '), ','),
    ("space-dot", Some(' '), '.'),
    ("apostrophe-dot", Some('\''), '.'),
    ("none-dot", None, '.'),
];

/// Currencies by code: symbol, one, more than one.
const CURRENCIES: [(&str, &str, &str, &str); 22] = [
    ("AED", "AED", "UAE dirham", "UAE dirhams"),
    ("AUD", "A$", "Australian dollar", "Australian dollars"),
    ("BRL", "R$", "Brazilian real", "Brazilian reais"),
    ("CAD", "CA$", "Canadian dollar", "Canadian dollars"),
    ("CHF", "CHF", "Swiss franc", "Swiss francs"),
    ("CNY", "CN¥", "Chinese yuan", "Chinese yuan"),
    ("DKK", "kr", "Danish krone", "Danish kroner"),
    ("EUR", "€", "euro", "euros"),
    ("GBP", "£", "British pound", "British pounds"),
    ("HKD", "HK$", "Hong Kong dollar", "Hong Kong dollars"),
    ("INR", "₹", "Indian rupee", "Indian rupees"),
    ("JPY", "¥", "Japanese yen", "Japanese yen"),
    ("KRW", "₩", "South Korean won", "South Korean won"),
    ("MXN", "MX$", "Mexican peso", "Mexican pesos"),
    ("NOK", "kr", "Norwegian krone", "Norwegian kroner"),
    ("NZD", "NZ$", "New Zealand dollar", "New Zealand dollars"),
    ("SAR", "SAR", "Saudi riyal", "Saudi riyals"),
    ("SEK", "kr", "Swedish krona", "Swedish kronor"),
    ("SGD", "SGD", "Singapore dollar", "Singapore dollars"),
    ("TRY", "₺", "Turkish lira", "Turkish lira"),
    ("USD", "$", "US dollar", "US dollars"),
    ("ZAR", "R", "South African rand", "South African rand"),
];

/// A currency's symbol and names by its code; `None` for a code not
/// in the built-in list, which shows by its code.
pub fn currency_names(code: &str) -> Option<(&'static str, &'static str, &'static str)> {
    CURRENCIES.iter().find(|(known, ..)| *known == code).map(|(_, s, one, more)| (*s, *one, *more))
}

impl NumberStyle {
    /// The style a column's type parameters set; a parameter it does
    /// not read is left at its default ([`check_number_style`] refuses
    /// one at load).
    pub fn of(spec: &ColumnSpec) -> Self {
        let mut style = Self::default();
        if spec.type_name.is_none() {
            return style;
        }
        if let Some((_, group, decimal)) = type_param(spec, "separators")
            .and_then(|name| SEPARATORS.iter().find(|(known, ..)| *known == name))
        {
            (style.group, style.decimal) = (*group, *decimal);
        }
        if type_param(spec, "negative") == Some("parens") {
            style.negative = Negative::Parentheses;
        }
        style.after = type_param(spec, "symbol") == Some("after");
        style.show = match type_param(spec, "show") {
            Some("code") => CurrencyShow::Code,
            Some("name") => CurrencyShow::Name,
            _ => CurrencyShow::Symbol,
        };
        style.code = type_param(spec, "code").map(str::to_owned);
        style
    }

    /// Whether the style is the default one, `-$1,234.50`.
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

/// Why a column's number style parameters are refused, if they are.
pub fn check_number_style(spec: &ColumnSpec) -> Result<(), String> {
    let allowed = |key: &str, values: &[&str]| match type_param(spec, key) {
        Some(value) if !values.contains(&value) => {
            Err(format!("the type parameter {key} is one of {}", values.join(", ")))
        }
        _ => Ok(()),
    };
    let names: Vec<&str> = SEPARATORS.iter().map(|(name, ..)| *name).collect();
    allowed("separators", &names)?;
    allowed("negative", &["minus", "parens"])?;
    allowed("symbol", &["before", "after"])?;
    allowed("show", &["symbol", "code", "name"])?;
    if let Some(code) = type_param(spec, "code")
        && !(code.len() == 3 && code.bytes().all(|b| b.is_ascii_uppercase()))
    {
        return Err("a currency code is three capital letters".to_owned());
    }
    if let Some(places) = type_param(spec, "decimals")
        && places.parse::<u8>().ok().is_none_or(|n| n > MAX_PARAM_DECIMALS)
    {
        return Err(format!("decimals is a whole number up to {MAX_PARAM_DECIMALS}"));
    }
    Ok(())
}

/// The format a column's numbers show in: its own, or, when it has the
/// plain format and is of the currency or percent type, the type's: a
/// currency's symbol from its code, two decimal places for a currency
/// and none for a percent unless `decimals` says.
pub fn number_format(spec: &ColumnSpec) -> Cow<'_, Format> {
    let Some(name) = spec.type_name.as_deref() else { return Cow::Borrowed(&spec.format) };
    if spec.format != Format::Plain {
        return Cow::Borrowed(&spec.format);
    }
    let places = |default: u8| {
        type_param(spec, "decimals")
            .and_then(|n| n.parse::<u8>().ok())
            .map_or(default, |n| n.min(MAX_PARAM_DECIMALS))
    };
    match type_id(name) {
        CURRENCY_TYPE => {
            let code = type_param(spec, "code").unwrap_or("");
            let symbol = currency_names(code).map_or(code, |(symbol, ..)| symbol);
            Cow::Owned(Format::Currency { symbol: symbol.to_owned(), decimals: places(2) })
        }
        PERCENT_TYPE | crate::PROGRESS_TYPE => Cow::Owned(Format::Percent { decimals: places(0) }),
        _ => Cow::Borrowed(&spec.format),
    }
}

/// A number's parts written in a style: whether it is below zero, the
/// whole part's digits, the fraction's digits, whether to separate
/// thousands, a currency symbol and a trailing percent sign.
pub(crate) struct Parts<'a> {
    pub sign: bool,
    pub whole: &'a str,
    pub fraction: &'a str,
    pub grouped: bool,
    pub symbol: Option<&'a str>,
    pub percent: bool,
}

/// Writes a number's parts in a style.
pub(crate) fn write(parts: Parts<'_>, style: &NumberStyle) -> String {
    let mut number = String::with_capacity(parts.whole.len() * 2 + parts.fraction.len() + 8);
    let len = parts.whole.len();
    for (index, digit) in parts.whole.chars().enumerate() {
        if let Some(group) = style.group.filter(|_| parts.grouped)
            && index > 0
            && (len - index).is_multiple_of(3)
        {
            number.push(group);
        }
        number.push(digit);
    }
    if !parts.fraction.is_empty() {
        number.push(style.decimal);
        number.push_str(parts.fraction);
    }
    if parts.percent {
        number.push('%');
    }
    let body = match parts.symbol {
        None => number,
        Some(symbol) => {
            let code = style.code.as_deref();
            match (style.show, code) {
                (CurrencyShow::Code, Some(code)) if style.after => format!("{number} {code}"),
                (CurrencyShow::Code, Some(code)) => format!("{code} {number}"),
                (CurrencyShow::Name, Some(code)) => {
                    let one = parts.whole == "1" && parts.fraction.bytes().all(|b| b == b'0');
                    match currency_names(code) {
                        Some((_, single, _)) if one => format!("{number} {single}"),
                        Some((_, _, plural)) => format!("{number} {plural}"),
                        None => format!("{number} {code}"),
                    }
                }
                _ if symbol.is_empty() => number,
                _ if style.after => format!("{number} {symbol}"),
                _ => format!("{symbol}{number}"),
            }
        }
    };
    match (parts.sign, style.negative) {
        (false, _) => body,
        (true, Negative::Minus) => format!("-{body}"),
        (true, Negative::Parentheses) => format!("({body})"),
    }
}

/// The other names a column's currency is written by: its code and
/// names, so "EUR 5" and "5 euros" read as the euro symbol would.
pub(crate) fn currency_aliases(style: &NumberStyle) -> Vec<&'static str> {
    let Some(code) = style.code.as_deref() else { return Vec::new() };
    match CURRENCIES.iter().find(|(known, ..)| *known == code) {
        Some((code, _, one, more)) => vec![*more, *one, *code],
        None => Vec::new(),
    }
}

/// Digits written with a style's separators, with the default ones in
/// their place: `1.234,5` under `dot-comma` is `1,234.5`.
pub(crate) fn to_default_separators<'a>(text: &'a str, style: &NumberStyle) -> Cow<'a, str> {
    if style.group == Some(',') && style.decimal == '.' {
        return Cow::Borrowed(text);
    }
    let spaces = style.group == Some(' ');
    Cow::Owned(
        text.chars()
            .map(|c| match c {
                _ if c == style.decimal => '.',
                _ if Some(c) == style.group => ',',
                '\u{a0}' | '\u{202f}' if spaces => ',',
                // The other default separator means nothing here.
                ',' | '.' => '\u{0}',
                _ => c,
            })
            .collect(),
    )
}
