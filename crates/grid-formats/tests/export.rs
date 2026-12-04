// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_core::*;
use grid_formats::*;

fn table() -> Table {
    let specs = vec![
        ColumnSpec::new("name", "Full name", ColumnType::Text),
        ColumnSpec::new("n", "Count", ColumnType::Int),
        ColumnSpec::new("x", "Score", ColumnType::Float),
        ColumnSpec::new("ok", "OK", ColumnType::Bool),
        ColumnSpec::new("day", "Day", ColumnType::Date),
        ColumnSpec::new("price", "Price", ColumnType::Decimal),
    ];
    let mut table = Table::new(specs);
    let price = |mantissa| Value::Decimal(Decimal { mantissa, scale: 2 });
    let day = Value::Date(days_from_date(2026, 12, 4).unwrap());
    let rows = [
        [
            Value::text("Ann, \"A\""),
            Value::Int(3),
            Value::Float(1.5),
            Value::Bool(true),
            day,
            price(-5),
        ],
        [
            Value::text("tab\there\nline"),
            Value::Null,
            Value::Float(f64::NAN),
            Value::Null,
            Value::Null,
            Value::Null,
        ],
    ];
    for row in rows {
        table.push(&row).unwrap();
    }
    table
}

const ALL: [usize; 6] = [0, 1, 2, 3, 4, 5];

#[test]
fn csv_and_tsv_carry_titles_quoting_and_order() {
    let table = table();
    let csv = export(
        &table,
        &[1, 0],
        &[1, 0],
        ExportOptions { format: ExportFormat::Csv, headers: true },
    );
    assert_eq!(csv, "Count,Full name\n,\"tab\there\nline\"\n3,\"Ann, \"\"A\"\"\"\n");
    let tsv =
        export(&table, &[0], &ALL, ExportOptions { format: ExportFormat::Tsv, headers: false });
    assert_eq!(tsv, "\"Ann, \"\"A\"\"\"\t3\t1.5\ttrue\t2026-12-04\t-0.05\n");
    // What was exported reads back.
    let back = read_delimited(&tsv, '\t');
    assert_eq!(back[0][0], "Ann, \"A\"");
}

#[test]
fn json_is_valid_and_typed() {
    let table = table();
    let keyed = ExportOptions { format: ExportFormat::Json, headers: true };
    let text = export(&table, &[0, 1], &ALL, keyed);
    let parsed: serde_json::Value = serde_json::from_str(&text).unwrap();
    assert_eq!(
        parsed,
        serde_json::json!([
            {"name": "Ann, \"A\"", "n": 3, "x": 1.5, "ok": true, "day": "2026-12-04", "price": -0.05},
            {"name": "tab\there\nline", "n": null, "x": "NaN", "ok": null, "day": null, "price": null},
        ])
    );
    let plain = ExportOptions { format: ExportFormat::Json, headers: false };
    let parsed: serde_json::Value =
        serde_json::from_str(&export(&table, &[1], &[1, 0], plain)).unwrap();
    assert_eq!(parsed, serde_json::json!([[null, "tab\there\nline"]]));
}

#[test]
fn rows_and_columns_out_of_range_are_skipped() {
    let table = table();
    let json = ExportOptions { format: ExportFormat::Json, headers: true };
    assert_eq!(export(&table, &[], &ALL, json), "[]\n");
    assert_eq!(export(&table, &[7], &[9], json), "[]\n");
    let csv = ExportOptions { format: ExportFormat::Csv, headers: true };
    assert_eq!(export(&table, &[0, 42], &[9, 1], csv), "Count\n3\n");
    // A control character is escaped.
    let mut odd = Table::new(vec![ColumnSpec::new("t", "T", ColumnType::Text)]);
    odd.push(&[Value::text("a\u{1}b\\")]).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(&export(&odd, &[0], &[0], json)).unwrap();
    assert_eq!(parsed[0]["t"], "a\u{1}b\\");
}
