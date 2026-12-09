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

#[test]
fn fields_past_the_header_get_columns_of_their_own() {
    let csv = "a,b\n1,2,3,4\n5,6\n";
    let table = import_delimited(csv, ',', Limits::default()).unwrap();
    let titles: Vec<&str> = table.specs().iter().map(|spec| spec.title.as_str()).collect();
    assert_eq!(titles, ["a", "b", "Column 3", "Column 4"]);
    assert_eq!(table.row(0), [Value::Int(1), Value::Int(2), Value::Int(3), Value::Int(4)]);
    assert_eq!(table.row(1), [Value::Int(5), Value::Int(6), Value::Null, Value::Null]);
    // Declared and inferred imports agree, and a position past the
    // header is found when a line has a field there.
    let inferred = import_delimited_with(csv, &ImportOptions::new(',')).unwrap();
    assert_eq!(inferred.specs(), table.specs());
    let options = ImportOptions::new(',')
        .columns(vec![ImportColumn::at(3, ColumnSpec::new("d", "", ColumnType::Int))]);
    let fourth = import_delimited_with(csv, &options).unwrap();
    assert_eq!(fourth.specs()[0].title, "Column 4");
    assert_eq!((fourth.get(0, 0), fourth.get(1, 0)), (Value::Int(4), Value::Null));
    let options = ImportOptions::new(',')
        .columns(vec![ImportColumn::at(4, ColumnSpec::new("e", "", ColumnType::Int))]);
    assert_eq!(import_delimited_with(csv, &options).unwrap_err(), ImportError::NoField(4));
    // Wider than the limit is refused, not cut.
    let limits = Limits { columns: 3, ..Limits::default() };
    let options = ImportOptions { limits: limits.clone(), ..ImportOptions::new(',') };
    assert_eq!(
        import_delimited_with(csv, &options).unwrap_err(),
        ImportError::TooManyColumns { given: 4, most: 3 }
    );
    assert_eq!(import_delimited(csv, ',', limits).unwrap_err(), SourceError::Limit("columns"));
}

#[test]
fn a_blank_line_in_one_column_is_an_empty_row() {
    let table = import_delimited("a\n1\n\n2\n", ',', Limits::default()).unwrap();
    let values: Vec<Value> = (0..table.len()).map(|row| table.get(row, 0)).collect();
    assert_eq!(values, [Value::Int(1), Value::Null, Value::Int(2)]);
    // Blank lines before the header are not rows; one at the end is.
    let table = import_delimited("\n\nname\nAda\n\n", ',', Limits::default()).unwrap();
    assert_eq!(table.specs()[0].title, "name");
    assert_eq!(table.len(), 2);
    assert_eq!((table.get(0, 0), table.get(1, 0)), (Value::text("Ada"), Value::Null));
    // Without a header line too.
    let options = ImportOptions { headers: false, ..ImportOptions::new(',') };
    let table = import_delimited_with("x\n\ny\n", &options).unwrap();
    assert_eq!(table.len(), 3);
    // In a wider file a blank line is skipped.
    let table = import_delimited("a,b\n1,2\n\n3,4\n", ',', Limits::default()).unwrap();
    assert_eq!(table.len(), 2);
}

#[test]
fn long_integers_stay_exact_and_words_stay_text() {
    let table =
        import_delimited("big,word\n9223372036854775808,nan\n1,inf\n", ',', Limits::default())
            .unwrap();
    assert_eq!((table.specs()[0].ty, table.specs()[1].ty), (ColumnType::Decimal, ColumnType::Text));
    let big = Decimal { mantissa: 9_223_372_036_854_775_808, scale: 0 };
    assert_eq!(table.get(0, 0), Value::Decimal(big));
    assert_eq!(table.get(1, 1), Value::text("inf"));
}

#[test]
fn titles_made_from_positions_never_repeat_a_title() {
    let titles = |table: &grid_core::Table| -> Vec<String> {
        table.specs().iter().map(|spec| spec.title.clone()).collect()
    };
    // The third field's made-up title is already the first header.
    let csv = "Column 3,b\nx,y,z\n";
    let table = import_delimited(csv, ',', Limits::default()).unwrap();
    assert_eq!(titles(&table), ["Column 3", "b", "Column 3 2"]);
    let inferred = import_delimited_with(csv, &ImportOptions::new(',')).unwrap();
    assert_eq!(inferred.specs(), table.specs());
    // Case and accents do not make a title different; an empty header
    // is titled by its position too; a suffix taken is skipped.
    let csv = "cOlUmN 4,,Column 4 2\n1,2,3,4\n";
    let table = import_delimited(csv, ',', Limits::default()).unwrap();
    assert_eq!(titles(&table), ["cOlUmN 4", "Column 2", "Column 4 2", "Column 4 3"]);
    // A declared title counts as taken; one given is kept as it is.
    let options = ImportOptions::new(',').columns(vec![
        ImportColumn::at(1, ColumnSpec::new("b", "Column 3", ColumnType::Text)),
        ImportColumn::at(2, ColumnSpec::new("c", "", ColumnType::Text)),
        ImportColumn::at(2, ColumnSpec::new("d", "Column 3", ColumnType::Text)),
    ]);
    let table = import_delimited_with("a,b\n1,2,3\n", &options).unwrap();
    assert_eq!(titles(&table), ["Column 3", "Column 3 2", "Column 3"]);
}

#[test]
fn a_missing_position_says_how_it_counts() {
    let options = ImportOptions::new(',')
        .columns(vec![ImportColumn::at(2, ColumnSpec::new("c", "", ColumnType::Text))]);
    let error = import_delimited_with("a\n1,2\n", &options).unwrap_err();
    assert_eq!(error, ImportError::NoField(2));
    assert_eq!(error.to_string(), "no line has a field at position 2, counting from 0");
}
