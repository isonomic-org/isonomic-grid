// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Import into declared columns: IDs, types, formats and choices as
//! given, columns found by position or header, and clear errors.

use grid_core::{ColumnId, ColumnSpec, ColumnType, Decimal, Format, Limits, SourceError, Value};
use grid_formats::{
    BadField, ImportColumn, ImportError, ImportOptions, import_delimited, import_delimited_with,
};

const CSV: &str = "Name,Amount,Level,Joined\nAda,12.50,high,2024-03-01\nGrace,,Low,\n";

fn amount() -> ColumnSpec {
    ColumnSpec::new("amount", "", ColumnType::Decimal)
        .format(Format::Currency { symbol: "$".into(), decimals: 2 })
}

#[test]
fn columns_are_made_as_declared() {
    let options = ImportOptions::new(',').columns(vec![
        ImportColumn::named("amount", amount()),
        ImportColumn::named(
            " LEVEL ",
            ColumnSpec::new("level", "Priority", ColumnType::Choice).choices(&["Low", "High"]),
        ),
        ImportColumn::at(0, ColumnSpec::new("who", "", ColumnType::Text).read_only(true)),
        ImportColumn::named("Joined", ColumnSpec::new("joined", "", ColumnType::Text)).inferred(),
    ]);
    let table = import_delimited_with(CSV, &options).unwrap();
    let specs = table.specs();
    let ids: Vec<&str> = specs.iter().map(|spec| spec.id.as_str()).collect();
    assert_eq!(ids, ["amount", "level", "who", "joined"]);
    let titles: Vec<&str> = specs.iter().map(|spec| spec.title.as_str()).collect();
    assert_eq!(titles, ["Amount", "Priority", "Name", "Joined"], "empty titles take the header");
    assert_eq!(specs[0].format, amount().format);
    assert!(!specs[2].editable);
    assert_eq!(specs[3].ty, ColumnType::Date, "inferred");
    assert_eq!(table.len(), 2);
    assert_eq!(table.get(0, 0), Value::Decimal(Decimal { mantissa: 1250, scale: 2 }));
    assert_eq!(table.get(1, 0), Value::Null);
    assert_eq!(table.get(0, 1), Value::Choice(1), "choices by label, any case");
    assert_eq!(table.get(1, 1), Value::Choice(0));
    assert_eq!(table.get(1, 2), Value::text("Grace"));
}

#[test]
fn no_columns_given_imports_as_before() {
    let given = import_delimited_with(CSV, &ImportOptions::new(',')).unwrap();
    let before = import_delimited(CSV, ',', Limits::default()).unwrap();
    assert_eq!(given.specs(), before.specs());
    for row in 0..before.len() {
        assert_eq!(given.row(row), before.row(row));
    }
}

#[test]
fn text_without_a_header_line() {
    let options = ImportOptions { headers: false, ..ImportOptions::new('\t') }
        .columns(vec![ImportColumn::at(1, ColumnSpec::new("n", "", ColumnType::Int))]);
    let table = import_delimited_with("a\t1\nb\t2\nc\n", &options).unwrap();
    assert_eq!(table.specs()[0].title, "Column 2");
    let values: Vec<Value> = (0..table.len()).map(|row| table.get(row, 0)).collect();
    assert_eq!(values, [Value::Int(1), Value::Int(2), Value::Null]);
    let by_header = ImportOptions { headers: false, ..ImportOptions::new(',') }
        .columns(vec![ImportColumn::named("a", ColumnSpec::new("a", "", ColumnType::Text))]);
    let error = import_delimited_with("a\n", &by_header).unwrap_err();
    assert_eq!(error, ImportError::NoHeaderLine("a".into()));
}

#[test]
fn errors_say_what_is_wrong() {
    let text = |id: &str| ColumnSpec::new(id, "", ColumnType::Text);
    let refused = |columns: Vec<ImportColumn>, csv: &str| {
        import_delimited_with(csv, &ImportOptions::new(',').columns(columns)).unwrap_err()
    };
    assert_eq!(
        refused(vec![ImportColumn::named("Missing", text("m"))], CSV),
        ImportError::NoHeader("Missing".into())
    );
    assert_eq!(
        refused(vec![ImportColumn::named("name", text("n"))], "Name,NAME\n1,2\n"),
        ImportError::SameHeader("name".into())
    );
    assert_eq!(refused(vec![ImportColumn::at(9, text("x"))], CSV), ImportError::NoField(9));
    assert_eq!(
        refused(vec![ImportColumn::at(0, text("x")), ImportColumn::at(1, text("x"))], CSV),
        ImportError::SameId(ColumnId::new("x"))
    );
    assert_eq!(refused(vec![ImportColumn::at(0, text(""))], CSV), ImportError::EmptyId);
    let bad =
        refused(vec![ImportColumn::named("Name", ColumnSpec::new("n", "", ColumnType::Int))], CSV);
    let ImportError::BadField { row, column, error } = &bad else { panic!("{bad:?}") };
    assert_eq!((*row, column.as_str(), error.text.as_str()), (1, "n", "Ada"));
    assert_eq!(bad.to_string(), "row 1, column \"n\": \"Ada\" is not a valid Int");

    let many: Vec<ImportColumn> =
        (0..3).map(|at| ImportColumn::at(0, text(&format!("c{at}")))).collect();
    let limits = Limits { columns: 2, ..Limits::default() };
    let options = ImportOptions { limits, ..ImportOptions::new(',') }.columns(many);
    assert_eq!(
        import_delimited_with(CSV, &options).unwrap_err(),
        ImportError::TooManyColumns { given: 3, most: 2 }
    );

    let limits = Limits { rows: 1, ..Limits::default() };
    let options = ImportOptions { limits, ..ImportOptions::new(',') };
    assert_eq!(
        import_delimited_with(CSV, &options).unwrap_err(),
        ImportError::Row { row: 2, error: SourceError::Limit("rows") }
    );
}

#[test]
fn bad_fields_can_be_left_empty() {
    let options = ImportOptions { bad_fields: BadField::Null, ..ImportOptions::new(',') }
        .columns(vec![ImportColumn::named("Joined", ColumnSpec::new("j", "", ColumnType::Int))]);
    let table = import_delimited_with(CSV, &options).unwrap();
    assert_eq!(table.get(0, 0), Value::Null);
    assert_eq!(table.len(), 2);
}

#[test]
fn any_input_gives_a_table_or_an_error() {
    let inputs = [
        "",
        "\n\n\n",
        "\"",
        "a,b\n\"open",
        "\u{feff}Name\n\u{0}",
        ",,,,\n,,,,,,,,\n",
        "Name\nAda,extra,fields\n",
    ];
    let columns = vec![
        ImportColumn::named("Name", ColumnSpec::new("n", "", ColumnType::Text)),
        ImportColumn::at(0, ColumnSpec::new("i", "", ColumnType::Int)).inferred(),
    ];
    for input in inputs {
        for options in [
            ImportOptions::new(','),
            ImportOptions::new(',').columns(columns.clone()),
            ImportOptions { headers: false, ..ImportOptions::new(',') },
        ] {
            match import_delimited_with(input, &options) {
                Ok(table) => assert!(table.specs().len() <= 2_000),
                Err(error) => assert!(!error.to_string().is_empty()),
            }
        }
    }
}
