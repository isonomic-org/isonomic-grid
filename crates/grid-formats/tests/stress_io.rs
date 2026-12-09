// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stress: large and hostile delimited text in, large exports out,
//! and the round trip between them. Cases that fail today are
//! ignored with the finding they belong to.

use grid_core::*;
use grid_formats::*;

fn spec(ty: ColumnType) -> ColumnSpec {
    ColumnSpec::new("a", "A", ty)
}

/// A file with every inferred type, quoted fields holding the
/// delimiter, quotes and line breaks, and empty fields.
fn file(rows: usize) -> String {
    let mut out = String::from("id,score,ok,day,at,note\n");
    for row in 0..rows {
        let note = match row % 5 {
            0 => "plain".to_owned(),
            1 => "\"with, comma\"".to_owned(),
            2 => "\"two\nlines\"".to_owned(),
            3 => "\"say \"\"hi\"\"\"".to_owned(),
            _ => String::new(),
        };
        let score = if row % 7 == 0 { String::new() } else { format!("{}.5", row % 1000) };
        out.push_str(&format!(
            "{row},{score},{},{:04}-{:02}-{:02},2024-03-{:02}T{:02}:30:00Z,{note}\n",
            row % 2 == 0,
            1900 + row % 200,
            1 + row % 12,
            1 + row % 28,
            1 + row % 28,
            row % 24,
        ));
    }
    out
}

#[test]
fn a_large_file_imports_exports_and_reads_back_the_same() {
    let rows = 60_000;
    let text = file(rows);
    let table = import_delimited(&text, ',', Limits::default()).unwrap();
    assert_eq!(table.len(), rows);
    let types: Vec<ColumnType> = table.specs().iter().map(|spec| spec.ty).collect();
    use ColumnType as T;
    assert_eq!(types, [T::Int, T::Float, T::Bool, T::Date, T::DateTime, T::Text]);
    assert_eq!(table.get(2, 5), Value::text("two\nlines"));
    assert_eq!(table.get(3, 5), Value::text("say \"hi\""));
    assert_eq!(table.get(7, 1), Value::Null);

    let columns: Vec<usize> = (0..table.specs().len()).collect();
    let export = export_delimited(&table, 0..table.len(), &columns, ExportOptions::file());
    assert_eq!((export.rows, export.truncated), (rows, false));
    let back = import_delimited(&export.text, ',', Limits::default()).unwrap();
    assert_eq!(back.len(), rows);
    for row in (0..rows).step_by(997) {
        assert_eq!(back.row(row), table.row(row), "row {row} reads back");
    }
}

#[test]
fn hostile_delimited_text_is_read_without_panic_or_blowup() {
    let cases = [
        "\"".repeat(1_000_001),
        format!("\"{}", "x".repeat(2_000_000)),
        ",".repeat(200_000),
        "\n".repeat(500_000),
        "\r".repeat(100_001),
        "\"\"\n".repeat(100_000),
        "a\"b\"c,\"d\"e\"\n".repeat(50_000),
        "\u{feff}\u{feff}a,b".to_owned(),
        "é,\u{0}\n\u{10ffff},\"\u{200b}\"".to_owned(),
    ];
    for text in &cases {
        let rows = read_delimited(text, ',');
        let fields: usize = rows.iter().map(Vec::len).sum();
        assert!(fields <= text.len() + 1);
        // A table within the column limit, or an error that says so.
        match import_delimited(text, ',', Limits::default()) {
            Ok(table) => assert!(table.specs().len() <= Limits::default().columns),
            Err(error) => assert_eq!(error, SourceError::Limit("columns")),
        }
    }
    // Every delimiter a host might choose, over text holding it.
    for delimiter in [',', '\t', ';', '|', '"', '\n', '\r', 'a', 'é'] {
        let rows = read_delimited("a,b\t\"c;d\"|e\né\r\nf", delimiter);
        assert!(!rows.is_empty());
    }
}

#[test]
fn a_file_past_the_row_limit_is_refused() {
    let limits = Limits { rows: 1_000, ..Limits::default() };
    let text = file(1_001);
    assert_eq!(
        import_delimited(&text, ',', limits.clone()).err(),
        Some(SourceError::Limit("rows"))
    );
    assert!(import_delimited(&file(1_000), ',', limits).is_ok());
}

#[test]
fn a_large_paste_becomes_edits_and_new_rows() {
    let columns = vec![
        ColumnSpec::new("n", "N", ColumnType::Int),
        ColumnSpec::new("s", "S", ColumnType::Text),
    ];
    let text: String = (0..100_000).map(|row| format!("{row}\tline {row}\n")).collect();
    let fields = read_delimited(&text, '\t');
    assert_eq!(fields.len(), 100_000);
    let rows: Vec<RowId> = (1..=40_000).map(RowId).collect();
    let edits = paste_edits(&fields, &rows, &columns, &columns).unwrap();
    let sets = edits.iter().filter(|edit| matches!(edit, Edit::SetCell { .. })).count();
    let inserts = edits.iter().filter(|edit| matches!(edit, Edit::InsertRow { .. })).count();
    assert_eq!((sets, inserts), (80_000, 60_000));
    // One bad field anywhere refuses the whole paste.
    let mut bad = fields.clone();
    bad[99_999][0] = "not a number".to_owned();
    assert!(paste_edits(&bad, &rows, &columns, &columns).is_err());
}

#[test]
fn every_parser_takes_hostile_text_without_panic() {
    let types = [
        ColumnType::Bool,
        ColumnType::Int,
        ColumnType::Float,
        ColumnType::Decimal,
        ColumnType::Text,
        ColumnType::Date,
        ColumnType::DateTime,
        ColumnType::Duration,
        ColumnType::Choice,
        ColumnType::Choices,
        ColumnType::Ref,
        ColumnType::Json,
        ColumnType::Bytes,
        ColumnType::Custom,
    ];
    let texts = [
        "",
        " ",
        "-",
        "+",
        ".",
        "-.",
        "1e400",
        "-1e400",
        "nan",
        "1.2.3",
        "٣",
        "１２",
        "é",
        "0x10",
        "99999999999999999999999999999999999999999",
        "-170141183460469231731687303715884105729",
        "9999-99-99",
        "0000-00-00",
        "2024-02-30",
        "2024-02-29",
        "-001-01-01",
        "+999-01-01",
        "2024-01-01T",
        "2024-01-01T25:00",
        "2024-01-01T23:59:59.9999999999",
        "2024-01-01T00:00+",
        "2024-01-01T00:00+05",
        "2024-01-01T00:00+aa:bb",
        "2024-01-01 00:00Z",
        "1.7976931348623157e308",
        "9223372036854775807",
        "9223372036854775808",
        "18446744073709551616",
        "abc",
        "ab",
        "a;b;;",
        ";",
        "\u{0}",
        "\u{10ffff}",
        "ff\u{e9}",
    ];
    let mut choices = spec(ColumnType::Choice).choices(&["A", "b", "é"]);
    for ty in types {
        choices.ty = ty;
        for text in texts {
            if let Ok(value) = parse_value(text, &choices) {
                assert!(ty.accepts(&value), "{text:?} as {ty:?} gave {value:?}");
                let _ = format_value(&value, &choices);
                let _ = display_value(&value, &choices);
            }
        }
    }
}

#[test]
fn a_huge_time_zone_offset_is_refused() {
    let datetime = spec(ColumnType::DateTime);
    for text in [
        "2020-01-01T00:00+999999999999999999:00",
        "2020-01-01T00:00-1000000000000:00",
        "2020-01-01T00:00+0:999999999999999999",
    ] {
        assert!(parse_value(text, &datetime).is_err(), "{text}");
    }
}

#[test]
fn an_offset_out_of_range_is_refused() {
    assert!(parse_value("2020-01-01T00:00+99:99", &spec(ColumnType::DateTime)).is_err());
}

#[test]
fn every_date_and_date_time_reads_back_from_its_plain_form() {
    let date = spec(ColumnType::Date);
    for days in [i32::MIN, -800_000, -719_529, 2_932_897, i32::MAX] {
        let value = Value::Date(days);
        assert_eq!(parse_value(&format_value(&value, &date), &date), Ok(value));
    }
    let datetime = spec(ColumnType::DateTime);
    for micros in [i64::MIN, i64::MAX] {
        let value = Value::DateTime(micros);
        assert_eq!(parse_value(&format_value(&value, &datetime), &datetime), Ok(value));
    }
}

#[test]
fn a_percent_that_cannot_be_scaled_still_reads_as_a_percent() {
    let percent = spec(ColumnType::Decimal).format(Format::Percent { decimals: 0 });
    let huge = Value::Decimal(Decimal { mantissa: i128::MAX, scale: 0 });
    assert_eq!(
        display_value(&huge, &percent),
        "17,014,118,346,046,923,173,168,730,371,588,410,572,700%"
    );
    let low = Value::Decimal(Decimal { mantissa: i128::MIN, scale: 1 });
    let two = spec(ColumnType::Decimal).format(Format::Percent { decimals: 2 });
    assert_eq!(
        display_value(&low, &two),
        "-1,701,411,834,604,692,317,316,873,037,158,841,057,280.00%"
    );
    // Floats too large to scale shift their digits the same way.
    let float = spec(ColumnType::Float).format(Format::Percent { decimals: 1 });
    let shown = display_value(&Value::Float(-f64::MAX), &float);
    assert!(shown.starts_with("-17,976,931,348,623,157") && shown.ends_with("00.0%"), "{shown}");
    // Values that scale show as before.
    assert_eq!(display_value(&Value::Float(0.125), &float), "12.5%");
}

#[test]
fn an_export_of_a_million_rows_stops_at_the_limit() {
    use grid_core::limits::MAX_EXPORT_ROWS;
    let mut table = Table::new(vec![
        ColumnSpec::new("n", "N", ColumnType::Int),
        ColumnSpec::new("s", "S", ColumnType::Text),
    ]);
    for row in 0..1_000 {
        table.push(&[Value::Int(row), Value::text("a,\"b\"")]).unwrap();
    }
    let rows = (0..MAX_EXPORT_ROWS + 10).map(|at| at % 1_000);
    let export = export_delimited(&table, rows, &[0, 1, 7], ExportOptions::file());
    assert_eq!((export.rows, export.truncated), (MAX_EXPORT_ROWS, true));
    assert!(export.text.starts_with("N,S\n0,\"a,\"\"b\"\"\"\n"));
}
