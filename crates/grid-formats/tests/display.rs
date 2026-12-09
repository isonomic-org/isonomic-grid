// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The text a cell shows under each number format, and a view
//! written out as delimited text.

use grid_core::limits::MAX_EXPORT_ROWS;
use grid_core::*;
use grid_formats::*;

fn dec(mantissa: i128, scale: u8) -> Value {
    Value::Decimal(Decimal { mantissa, scale })
}

fn shown(value: &Value, format: Format) -> String {
    let ty = match value {
        Value::Int(_) => ColumnType::Int,
        Value::Float(_) => ColumnType::Float,
        Value::Text(_) => ColumnType::Text,
        Value::Date(_) => ColumnType::Date,
        _ => ColumnType::Decimal,
    };
    display_value(value, &ColumnSpec::new("v", "V", ty).format(format))
}

fn number(decimals: u8, grouped: bool) -> Format {
    Format::Number { decimals, grouped }
}

fn money(decimals: u8) -> Format {
    Format::Currency { symbol: "$".to_owned(), decimals }
}

#[test]
fn plain_is_the_text_form() {
    for value in [Value::Int(-1234567), dec(-5, 3), Value::Float(0.1), Value::text("a")] {
        let spec = ColumnSpec::new("v", "V", ColumnType::Text);
        assert_eq!(display_value(&value, &spec), format_value(&value, &spec));
    }
    assert_eq!(ColumnSpec::new("v", "V", ColumnType::Int).format, Format::Plain);
}

#[test]
fn numbers_show_fixed_places_and_groups() {
    assert_eq!(shown(&Value::Int(1234567), number(0, true)), "1,234,567");
    assert_eq!(shown(&Value::Int(1234567), number(2, false)), "1234567.00");
    assert_eq!(shown(&Value::Int(-999), number(0, true)), "-999");
    assert_eq!(shown(&Value::Int(-1000), number(1, true)), "-1,000.0");
    assert_eq!(shown(&Value::Int(0), number(0, true)), "0");
    assert_eq!(shown(&Value::Int(i64::MIN), number(0, true)), "-9,223,372,036,854,775,808");
    assert_eq!(shown(&Value::Float(1234.5678), number(2, true)), "1,234.57");
    assert_eq!(shown(&Value::Float(-0.001), number(2, true)), "0.00");
    assert_eq!(shown(&Value::Float(-0.0), number(1, false)), "0.0");
    assert_eq!(shown(&Value::Float(1e21), number(0, true)), "1,000,000,000,000,000,000,000");
    assert_eq!(shown(&dec(123456, 3), number(2, true)), "123.46");
    assert_eq!(shown(&dec(5, 1), number(3, false)), "0.500");
    assert_eq!(shown(&dec(-1, 3), number(2, false)), "0.00");
}

#[test]
fn decimals_round_half_away_from_zero_exactly() {
    assert_eq!(shown(&dec(125, 2), number(1, false)), "1.3");
    assert_eq!(shown(&dec(-125, 2), number(1, false)), "-1.3");
    assert_eq!(shown(&dec(1249, 3), number(1, false)), "1.2");
    assert_eq!(shown(&dec(5, 1), number(0, false)), "1");
    assert_eq!(shown(&dec(49, 2), number(0, false)), "0");
    assert_eq!(shown(&dec(9995, 3), number(2, true)), "10.00");
    assert_eq!(shown(&dec(999_995, 3), number(2, true)), "1,000.00");
    // Beyond what a float holds.
    assert_eq!(shown(&dec(90_071_992_547_409_935, 1), number(0, true)), "9,007,199,254,740,994");
    assert_eq!(
        shown(&dec(i128::MAX, 0), number(0, false)),
        "170141183460469231731687303715884105727"
    );
    assert_eq!(shown(&dec(i128::MIN, 39), number(2, false)), "-0.17");
    assert_eq!(shown(&dec(i128::MAX, 255), number(2, false)), "0.00");
    assert_eq!(shown(&dec(1, 0), number(255, false)), format!("1.{}", "0".repeat(28)));
}

#[test]
fn floats_round_from_their_binary_value_with_ties_to_even() {
    assert_eq!(shown(&Value::Float(0.125), number(2, false)), "0.12");
    assert_eq!(shown(&Value::Float(0.375), number(2, false)), "0.38");
    assert_eq!(shown(&Value::Float(-0.125), number(2, false)), "-0.12");
    assert_eq!(shown(&Value::Float(2.5), number(0, false)), "2");
    // 2.675 is held as a little less than itself.
    assert_eq!(shown(&Value::Float(2.675), number(2, false)), "2.67");
    // The same numbers as decimals round half away from zero.
    assert_eq!(shown(&dec(125, 3), number(2, false)), "0.13");
    assert_eq!(shown(&dec(2675, 3), number(2, false)), "2.68");
}

#[test]
fn currency_and_percent() {
    assert_eq!(shown(&dec(123456, 2), money(2)), "$1,234.56");
    assert_eq!(shown(&dec(-123456, 2), money(2)), "-$1,234.56");
    assert_eq!(shown(&Value::Int(5), money(0)), "$5");
    assert_eq!(
        shown(&Value::Float(0.5), Format::Currency { symbol: "€ ".into(), decimals: 2 }),
        "€ 0.50"
    );
    assert_eq!(shown(&dec(5, 1), Format::Percent { decimals: 0 }), "50%");
    assert_eq!(shown(&dec(12345, 4), Format::Percent { decimals: 1 }), "123.5%");
    assert_eq!(shown(&Value::Int(12), Format::Percent { decimals: 0 }), "1,200%");
    assert_eq!(shown(&Value::Float(-0.256), Format::Percent { decimals: 1 }), "-25.6%");
    assert_eq!(shown(&dec(1, 3), Format::Percent { decimals: 2 }), "0.10%");
    // A percentage too large to shift in an integer still shows as one.
    let huge = shown(&dec(i128::MAX, 0), Format::Percent { decimals: 0 });
    assert_eq!(huge, "17,014,118,346,046,923,173,168,730,371,588,410,572,700%");
}

#[test]
fn what_a_format_does_not_cover_shows_plain() {
    for format in [number(2, true), money(2), Format::Percent { decimals: 1 }] {
        assert_eq!(shown(&Value::Null, format.clone()), "");
        assert_eq!(shown(&Value::text("n/a"), format.clone()), "n/a");
        assert_eq!(shown(&Value::Date(0), format.clone()), "1970-01-01");
        assert_eq!(shown(&Value::Float(f64::NAN), format.clone()), "NaN");
        assert_eq!(shown(&Value::Float(f64::INFINITY), format.clone()), "inf");
    }
    // A percentage that leaves the float range still shows as one: the
    // float's digits with the point moved.
    let spec = ColumnSpec::new("v", "V", ColumnType::Float);
    let plain = format_value(&Value::Float(f64::MAX), &spec);
    let percent = shown(&Value::Float(f64::MAX), Format::Percent { decimals: 0 });
    assert!(
        percent.starts_with("17,976,931,348,623,157") && percent.ends_with("800%"),
        "{percent}"
    );
    assert_eq!(percent.trim_end_matches('%').replace(',', "").len(), plain.len() + 2);
}

#[test]
fn a_format_survives_serialization_and_old_columns_read_as_plain() {
    let spec = ColumnSpec::new("v", "V", ColumnType::Decimal).format(money(2));
    let json = serde_json::to_string(&spec).unwrap();
    assert_eq!(serde_json::from_str::<ColumnSpec>(&json).unwrap(), spec);
    let old = r#"{"id":"v","title":"V","ty":"Int","choices":[],"editable":true}"#;
    assert_eq!(serde_json::from_str::<ColumnSpec>(old).unwrap().format, Format::Plain);
}

fn sales() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("item", "Item, name", ColumnType::Text),
        ColumnSpec::new("price", "Price", ColumnType::Decimal).format(money(2)),
        ColumnSpec::new("share", "Share", ColumnType::Float)
            .format(Format::Percent { decimals: 0 }),
    ]);
    table.push(&[Value::text("pen"), dec(123450, 2), Value::Float(0.25)]).unwrap();
    table.push(&[Value::text("a \"b\""), Value::Null, Value::Null]).unwrap();
    table.push(&[Value::text("ink"), dec(5, 1), Value::Float(1.0)]).unwrap();
    table
}

#[test]
fn a_view_exports_in_its_own_order() {
    let table = sales();
    let export = export_delimited(&table, [2, 0, 1], &[1, 0], ExportOptions::file());
    assert_eq!(export.text, "Price,\"Item, name\"\n0.5,ink\n1234.50,pen\n,\"a \"\"b\"\"\"\n");
    assert_eq!((export.rows, export.truncated), (3, false));

    let shown = ExportOptions { delimiter: '\t', headers: false, formatted: true };
    let export = export_delimited(&table, [0, 2], &[0, 1, 2], shown);
    assert_eq!(export.text, "pen\t$1,234.50\t25%\nink\t$0.50\t100%\n");

    // The plain export reads back as the same values.
    let plain = export_delimited(&table, 0..3, &[0, 1, 2], ExportOptions::file());
    let back = read_delimited(&plain.text, ',');
    assert_eq!(back.len(), 4);
    for (row, fields) in back[1..].iter().enumerate() {
        for (column, field) in fields.iter().enumerate() {
            let spec = &table.specs()[column];
            assert_eq!(parse_value(field, spec).unwrap(), table.get(row, column));
        }
    }
}

#[test]
fn export_skips_what_the_table_lacks_and_stops_at_the_limit() {
    let table = sales();
    let export = export_delimited(&table, [7, 1, usize::MAX], &[9, 0], ExportOptions::file());
    assert_eq!(export.text, "\"Item, name\"\n\"a \"\"b\"\"\"\n");
    assert_eq!((export.rows, export.truncated), (1, false));

    let none = export_delimited(&table, [], &[], ExportOptions::file());
    assert_eq!((none.text.as_str(), none.rows, none.truncated), ("\n", 0, false));

    let mut one = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
    one.push(&[Value::Int(7)]).unwrap();
    let options = ExportOptions { headers: false, ..ExportOptions::file() };
    let at_limit = export_delimited(&one, std::iter::repeat_n(0, MAX_EXPORT_ROWS), &[0], options);
    assert_eq!((at_limit.rows, at_limit.truncated), (MAX_EXPORT_ROWS, false));
    assert_eq!(at_limit.text.len(), 2 * MAX_EXPORT_ROWS);
    let past = export_delimited(&one, std::iter::repeat(0), &[0], options);
    assert_eq!((past.rows, past.truncated), (MAX_EXPORT_ROWS, true));
    assert_eq!(past.text.len(), 2 * MAX_EXPORT_ROWS);
}

#[test]
fn a_decimal_of_any_scale_shows_without_failing() {
    let spec = ColumnSpec::new("v", "V", ColumnType::Decimal);
    for value in [dec(1, 255), dec(i128::MIN, 255), dec(i128::MAX, 38), dec(-1, 29)] {
        // Plain shows the text form, which reads back.
        let text = display_value(&value, &spec);
        assert_eq!(parse_value(&text, &spec), Ok(value.clone()), "{text}");
        for format in [number(28, true), money(2), Format::Percent { decimals: 3 }] {
            assert!(!shown(&value, format).is_empty());
        }
    }
    assert_eq!(shown(&dec(1, 29), number(28, false)), format!("0.{}", "0".repeat(28)));
    assert_eq!(shown(&dec(5, 29), number(28, false)), format!("0.{}1", "0".repeat(27)));
}
