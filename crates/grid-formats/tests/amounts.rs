// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Currency and percent columns: numbers read in the form their
//! column shows them, exact sums, filters on percents.

use grid_core::{
    AggregateFn, ColumnFilter, ColumnSpec, ColumnType, Condition, ConditionKind, Decimal,
    FilterContext, Format, Table, Value,
};
use grid_formats::{display_value, format_value, parse_condition, parse_value};

fn money(symbol: &str, decimals: u8) -> ColumnSpec {
    ColumnSpec::new("m", "M", ColumnType::Decimal)
        .format(Format::Currency { symbol: symbol.into(), decimals })
}

fn percent(ty: ColumnType) -> ColumnSpec {
    ColumnSpec::new("p", "P", ty).format(Format::Percent { decimals: 1 })
}

fn decimal(mantissa: i128, scale: u8) -> Value {
    Value::Decimal(Decimal { mantissa, scale })
}

#[test]
fn a_percent_reads_and_shows_as_a_share_of_one() {
    let float = percent(ColumnType::Float);
    assert_eq!(parse_value("25%", &float), Ok(Value::Float(0.25)));
    assert_eq!(parse_value("12.5%", &float), Ok(Value::Float(0.125)));
    assert_eq!(display_value(&Value::Float(0.25), &float), "25.0%");
    // The plain form still reads as itself.
    assert_eq!(parse_value("0.25", &float), Ok(Value::Float(0.25)));
    let exact = percent(ColumnType::Decimal);
    assert_eq!(parse_value("25%", &exact), Ok(decimal(25, 2)));
    // Below zero and above one hundred read back from what they show.
    for shown in ["-12.5%", "250.0%", "1,250.0%"] {
        let value = parse_value(shown, &float).unwrap();
        assert_eq!(display_value(&value, &float), shown);
    }
}

#[test]
fn an_amount_reads_with_its_symbol_separators_and_parentheses() {
    let dollars = money("$", 2);
    assert_eq!(parse_value("$1,234.50", &dollars), Ok(decimal(123_450, 2)));
    assert_eq!(parse_value("(1,234.50)", &dollars), Ok(decimal(-123_450, 2)));
    assert_eq!(parse_value("-$0.01", &dollars), Ok(decimal(-1, 2)));
    let shown = display_value(&decimal(-123_450, 2), &dollars);
    assert_eq!(parse_value(&shown, &dollars), Ok(decimal(-123_450, 2)));
    // Another currency's symbol is refused, not read as a number.
    assert!(parse_value("$1,234.50", &money("€", 2)).is_err());
    // Separators that do not fall every three digits are refused.
    assert!(parse_value("1,23.00", &dollars).is_err());
    // A plain column reads only the plain form.
    let plain = ColumnSpec::new("n", "N", ColumnType::Decimal);
    assert!(parse_value("1,234", &plain).is_err());
}

#[test]
fn a_currency_without_minor_units_shows_no_decimal_mark() {
    let yen = money("¥", 0);
    assert_eq!(display_value(&decimal(1_234_567, 0), &yen), "¥1,234,567");
    assert_eq!(parse_value("¥1,234,567", &yen), Ok(decimal(1_234_567, 0)));
}

#[test]
fn null_in_a_currency_column_shows_nothing() {
    assert_eq!(display_value(&Value::Null, &money("$", 2)), "");
    assert_eq!(parse_value("  ", &money("$", 2)), Ok(Value::Null));
}

#[test]
fn a_thousand_cents_sum_to_exactly_ten_and_average_in_the_currency() {
    let spec = money("$", 2);
    let mut table = Table::new(vec![spec.clone()]);
    for _ in 0..1_000 {
        table.push(&[decimal(1, 2)]).unwrap();
    }
    let rows: Vec<u32> = (0..1_000).collect();
    let sum = grid_query::aggregate(&table, 0, AggregateFn::Sum, &rows);
    assert_eq!(format_value(&sum, &spec), "10.00");
    assert_eq!(display_value(&sum, &spec), "$10.00");
    let average = grid_query::aggregate(&table, 0, AggregateFn::Average, &rows);
    assert_eq!(display_value(&average, &spec), "$0.01");
}

#[test]
fn a_filter_between_ten_and_twenty_percent_keeps_both_ends() {
    let spec = percent(ColumnType::Float);
    let condition = parse_condition(ConditionKind::Between, "10%", "20%", &spec).unwrap().unwrap();
    assert_eq!(condition, Condition::Between(Value::Float(0.1), Value::Float(0.2)));
    let mut table = Table::new(vec![spec.clone()]);
    for share in [0.05, 0.1, 0.15, 0.2, 0.25] {
        table.push(&[Value::Float(share)]).unwrap();
    }
    let context = FilterContext { today: 0, utc_offset_minutes: 0, week_start: 0 };
    let filter = ColumnFilter::new("p", condition).to_filter(&spec, &context).unwrap();
    let kept = grid_query::matching(&table, &filter).unwrap();
    let kept: Vec<usize> = (0..5).filter(|row| kept.get(*row)).collect();
    assert_eq!(kept, [1, 2, 3]);
}
