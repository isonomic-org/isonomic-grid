// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Number styles set by type parameters: separators, negatives in
//! parentheses, a currency named by symbol, code or name, before or
//! after the amount; currency and percent types; what is refused.

use grid_core::{ColumnSpec, ColumnType, Decimal, Format, Value};
use grid_formats::{
    CURRENCY_TYPE, NumberStyle, TypeError, TypeRegistry, display_value, format_value, parse_value,
};

fn dec(text: &str) -> Value {
    match parse_value(text, &ColumnSpec::new("d", "D", ColumnType::Decimal)) {
        Ok(value) => value,
        Err(error) => panic!("{text}: {error:?}"),
    }
}

fn money(name: &str) -> ColumnSpec {
    ColumnSpec::new("price", "Price", ColumnType::Decimal)
        .format(Format::Currency { symbol: "€".into(), decimals: 2 })
        .type_name(name)
}

#[test]
fn separators_and_a_symbol_after_the_amount() {
    let spec = money("currency(code=EUR, separators=dot-comma, symbol=after)");
    assert_eq!(display_value(&dec("1234.5"), &spec), "1.234,50 €");
    assert_eq!(display_value(&dec("-1234567.891"), &spec), "-1.234.567,89 €");
    assert_eq!(parse_value("1.234,50 €", &spec), Ok(dec("1234.50")));
    assert_eq!(parse_value("-1.234,50", &spec), Ok(dec("-1234.50")));
    // The plain form reads first and stays the plain form.
    assert_eq!(format_value(&dec("1234.5"), &spec), "1234.5");
    assert_eq!(parse_value("1234.5", &spec), Ok(dec("1234.5")));
    let spaced = money("currency(separators=space-comma)");
    assert_eq!(display_value(&dec("1234567.5"), &spaced), "€1 234 567,50");
    assert_eq!(parse_value("€1 234 567,50", &spaced), Ok(dec("1234567.50")));
    assert_eq!(parse_value("1\u{a0}234,5", &spaced), Ok(dec("1234.5")));
    let swiss = money("currency(separators=apostrophe-dot)");
    assert_eq!(display_value(&dec("1234.5"), &swiss), "€1'234.50");
}

#[test]
fn negatives_in_parentheses() {
    let spec = money("currency(negative=parens)");
    assert_eq!(display_value(&dec("-5"), &spec), "(€5.00)");
    assert_eq!(display_value(&dec("5"), &spec), "€5.00");
    assert_eq!(parse_value("(€5.00)", &spec), Ok(dec("-5.00")));
    let percent = ColumnSpec::new("p", "P", ColumnType::Float)
        .format(Format::Percent { decimals: 1 })
        .type_name("percent(negative=parens)");
    assert_eq!(display_value(&Value::Float(-0.125), &percent), "(12.5%)");
}

#[test]
fn a_currency_by_code_or_by_name() {
    let code = money("currency(code=EUR, show=code)");
    assert_eq!(display_value(&dec("1234.5"), &code), "EUR 1,234.50");
    assert_eq!(display_value(&dec("-3"), &code), "-EUR 3.00");
    assert_eq!(parse_value("EUR 1,234.50", &code), Ok(dec("1234.50")));
    // The symbol still reads.
    assert_eq!(parse_value("€7", &code), Ok(dec("7")));
    let after = money("currency(code=EUR, show=code, symbol=after)");
    assert_eq!(display_value(&dec("5"), &after), "5.00 EUR");
    let name = money("currency(code=EUR, show=name)");
    assert_eq!(display_value(&dec("2"), &name), "2.00 euros");
    assert_eq!(display_value(&dec("1"), &name), "1.00 euro");
    assert_eq!(parse_value("5 euros", &name), Ok(dec("5")));
    assert_eq!(parse_value("1 euro", &name), Ok(dec("1")));
    // A code not in the built-in list shows by its code.
    let rare = money("currency(code=XYZ, show=name)");
    assert_eq!(display_value(&dec("2"), &rare), "2.00 XYZ");
    // Another currency is still refused.
    assert!(parse_value("$5", &name).is_err());
}

#[test]
fn currency_and_percent_are_types_of_their_own() {
    let types = TypeRegistry::new();
    for ty in [ColumnType::Int, ColumnType::Float, ColumnType::Decimal] {
        let spec = ColumnSpec::new("c", "C", ty).type_name("currency(code=USD)");
        assert_eq!(&*types.resolve(&spec).id, CURRENCY_TYPE, "{ty:?}");
        assert!(types.resolve(&spec).editable);
    }
    let text = ColumnSpec::new("c", "C", ColumnType::Text).type_name("currency(code=USD)");
    assert!(!types.knows(&text), "a currency is a number");
    // With the plain format the type's own: the code's symbol, two places.
    let usd = ColumnSpec::new("c", "C", ColumnType::Int).type_name("currency(code=USD)");
    assert_eq!(display_value(&Value::Int(1234), &usd), "$1,234.00");
    assert_eq!(parse_value("$1,234.00", &usd), Ok(Value::Int(1234)));
    let yen =
        ColumnSpec::new("c", "C", ColumnType::Int).type_name("currency(code=JPY, decimals=0)");
    assert_eq!(display_value(&Value::Int(1500), &yen), "¥1,500");
    let share = ColumnSpec::new("p", "P", ColumnType::Float).type_name("percent");
    assert_eq!(display_value(&Value::Float(0.25), &share), "25%");
    assert_eq!(parse_value("25%", &share), Ok(Value::Float(0.25)));
    let fine = ColumnSpec::new("p", "P", ColumnType::Decimal).type_name("percent(decimals=1)");
    assert_eq!(display_value(&dec("0.1234"), &fine), "12.3%");
    // A column's own format comes first.
    let own = usd.clone().format(Format::Number { decimals: 1, grouped: false });
    assert_eq!(display_value(&Value::Int(1234), &own), "1234.0");
}

#[test]
fn bad_parameters_are_refused_at_load() {
    let types = TypeRegistry::new();
    for name in [
        "currency(separators=dots)",
        "currency(negative=red)",
        "currency(code=eur)",
        "currency(code=EUR",
        "currency(show=emoji)",
        "percent(decimals=99)",
    ] {
        let spec = ColumnSpec::new("c", "C", ColumnType::Decimal).type_name(name);
        assert!(matches!(types.check(&spec), Err(TypeError::BadConfig(..))), "{name}");
    }
    let long = format!("currency(code=EUR, {})", "x".repeat(2_000));
    let spec = ColumnSpec::new("c", "C", ColumnType::Decimal).type_name(&long);
    assert!(types.check(&spec).is_err());
    let fine = ColumnSpec::new("c", "C", ColumnType::Decimal)
        .type_name("currency(code=EUR, separators=dot-comma, negative=parens, show=name)");
    assert_eq!(types.check(&fine), Ok(()));
    // A parameter the style does not read is left at its default.
    assert!(NumberStyle::of(&ColumnSpec::new("c", "C", ColumnType::Int)).is_default());
}

/// A fixed-seed generator, so the run is the same every time.
fn next(seed: &mut u64) -> u64 {
    *seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1_442_695_040_888_963_407);
    *seed >> 11
}

#[test]
fn every_style_reads_back_what_it_shows() {
    let styles = [
        "currency(code=EUR)",
        "currency(code=EUR, separators=dot-comma, symbol=after)",
        "currency(code=EUR, separators=space-comma, negative=parens)",
        "currency(code=CHF, separators=apostrophe-dot, show=code)",
        "currency(code=EUR, separators=none-dot, show=name)",
        "currency(code=USD, negative=parens, show=code, symbol=after)",
    ];
    let mut seed = 7;
    for name in styles {
        let spec = ColumnSpec::new("c", "C", ColumnType::Decimal).type_name(name);
        for _ in 0..1_000 {
            let mantissa = (next(&mut seed) % 2_000_000_000) as i128 - 1_000_000_000;
            let value = Value::Decimal(Decimal { mantissa, scale: 2 });
            let shown = display_value(&value, &spec);
            assert_eq!(parse_value(&shown, &spec), Ok(value.clone()), "{name}: {shown}");
            assert_eq!(parse_value(&format_value(&value, &spec), &spec), Ok(value));
        }
    }
}
