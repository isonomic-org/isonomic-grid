// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Reading a number in the form its column shows it: a currency
//! symbol, thousands separators, a trailing percent sign and an
//! amount in parentheses.

use grid_core::{ColumnSpec, Format};

use crate::number_style::{NumberStyle, currency_aliases, number_format, to_default_separators};

/// The plain number text for text written in a column's format, or
/// `None` when the text is not in that format. A currency column takes
/// its own symbol, before or after a minus sign, and no other; a
/// percent column takes a trailing percent sign and moves the point
/// two places left, so "25%" is 0.25; every format but the plain one
/// takes thousands separators every three digits and a negative amount
/// in parentheses, "(1,234.50)".
#[cfg(test)]
fn plain_number(text: &str, format: &Format) -> Option<String> {
    plain_number_in(text, format, &NumberStyle::default())
}

/// The plain number text for text a column shows, in the column's
/// own format and style ([`number_format`], [`NumberStyle`]).
pub(crate) fn shown_number(text: &str, spec: &ColumnSpec) -> Option<String> {
    plain_number_in(text, &number_format(spec), &NumberStyle::of(spec))
}

/// [`plain_number`] in a style: its separators, and a currency also by
/// its code and names.
fn plain_number_in(text: &str, format: &Format, style: &NumberStyle) -> Option<String> {
    if matches!(format, Format::Plain) {
        return None;
    }
    let mut rest = text.trim();
    let mut negative = false;
    if let Some(inner) = rest.strip_prefix('(').and_then(|inner| inner.strip_suffix(')')) {
        negative = true;
        rest = inner.trim();
    }
    let mut minus = |rest: &mut &str| {
        if let Some(after) = rest.strip_prefix('-') {
            *rest = after.trim_start();
            negative = !negative;
            return negative;
        }
        true
    };
    // A minus inside parentheses makes no sense.
    if !minus(&mut rest) {
        return None;
    }
    let mut shift = 0;
    match format {
        Format::Currency { symbol, .. } => {
            let names = std::iter::once(symbol.trim()).chain(currency_aliases(style));
            for symbol in names.filter(|symbol| !symbol.is_empty()) {
                if let Some(after) = rest.strip_prefix(symbol) {
                    rest = after.trim_start();
                    if !minus(&mut rest) {
                        return None;
                    }
                    break;
                } else if let Some(before) = rest.strip_suffix(symbol) {
                    rest = before.trim_end();
                    break;
                }
            }
        }
        Format::Percent { .. } => {
            if let Some(before) = rest.strip_suffix('%') {
                rest = before.trim_end();
                shift = 2;
            }
        }
        _ => {}
    }
    let digits = ungrouped(&to_default_separators(rest, style))?;
    let digits = if shift > 0 { point_left(&digits, shift) } else { digits };
    Some(if negative { format!("-{digits}") } else { digits })
}

/// Digits with an optional point, thousands separators taken out when
/// they fall every three digits.
fn ungrouped(text: &str) -> Option<String> {
    let (whole, fraction) = match text.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (text, None),
    };
    let digits = |part: &str| !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    let mut groups = whole.split(',');
    let first = groups.next()?;
    let mut plain = first.to_owned();
    let grouped = whole.contains(',');
    if !(digits(first) || first.is_empty() && fraction.is_some() && !grouped) {
        return None;
    }
    if grouped && first.len() > 3 {
        return None;
    }
    for group in groups {
        if group.len() != 3 || !digits(group) {
            return None;
        }
        plain.push_str(group);
    }
    match fraction {
        Some(fraction) if digits(fraction) => Some(format!("{plain}.{fraction}")),
        Some(_) => None,
        None => Some(plain),
    }
}

/// Moves the point of unsigned digits `places` to the left.
fn point_left(digits: &str, places: usize) -> String {
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let whole = format!("{whole:0>width$}", width = places + 1);
    let (whole, moved) = whole.split_at(whole.len() - places);
    format!("{whole}.{moved}{fraction}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn money() -> Format {
        Format::Currency { symbol: "$".into(), decimals: 2 }
    }

    #[test]
    fn amounts_read_back_to_plain_numbers() {
        let percent = Format::Percent { decimals: 1 };
        assert_eq!(plain_number("$1,234.50", &money()).as_deref(), Some("1234.50"));
        assert_eq!(plain_number("(1,234.50)", &money()).as_deref(), Some("-1234.50"));
        assert_eq!(plain_number("($1,234.50)", &money()).as_deref(), Some("-1234.50"));
        assert_eq!(plain_number("-$5", &money()).as_deref(), Some("-5"));
        assert_eq!(plain_number("$-5", &money()).as_deref(), Some("-5"));
        assert_eq!(plain_number("5 $", &money()).as_deref(), Some("5"));
        assert_eq!(plain_number("25%", &percent).as_deref(), Some("0.25"));
        assert_eq!(plain_number("12.5%", &percent).as_deref(), Some("0.125"));
        assert_eq!(plain_number("-150%", &percent).as_deref(), Some("-1.50"));
        assert_eq!(plain_number("0.5%", &percent).as_deref(), Some("0.005"));
        assert_eq!(plain_number("1,000%", &percent).as_deref(), Some("10.00"));
    }

    #[test]
    fn other_forms_are_not_amounts() {
        let euro = Format::Currency { symbol: "€".into(), decimals: 2 };
        assert_eq!(plain_number("$1,234.50", &euro), None);
        assert_eq!(plain_number("1,23,4", &money()), None);
        assert_eq!(plain_number("1234,567", &money()), None);
        assert_eq!(plain_number("(-5)", &money()), None);
        assert_eq!(plain_number("5", &Format::Plain), None);
        assert_eq!(plain_number("", &money()), None);
        assert_eq!(plain_number("1.2.3", &money()), None);
    }
}
