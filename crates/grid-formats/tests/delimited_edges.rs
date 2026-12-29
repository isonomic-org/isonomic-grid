// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_core::*;
use grid_formats::*;
use grid_query::{MemorySource, ViewRow};

fn owned(rows: &[&[&str]]) -> Vec<Vec<String>> {
    rows.iter().map(|row| row.iter().map(|field| (*field).to_owned()).collect()).collect()
}

#[test]
fn reader_handles_quotes_and_line_breaks_at_the_edges() {
    // Every kind of line break ends a row. In text wider than one
    // column blank lines are skipped; in one column each is an empty field.
    assert_eq!(
        read_delimited("a,1\rb,2\r\nc,3\n\n\r\r\nd,4\r", ','),
        owned(&[&["a", "1"], &["b", "2"], &["c", "3"], &["d", "4"]])
    );
    assert_eq!(
        read_delimited("a\rb\r\nc\n\n\r\r\nd\r", ','),
        owned(&[&["a"], &["b"], &["c"], &[""], &[""], &[""], &["d"]])
    );
    // A quoted empty field is a row of its own in text of any width.
    assert_eq!(read_delimited("\"\"\n\n\"\"", ','), owned(&[&[""], &[""], &[""]]));
    assert_eq!(read_delimited("\"\"\n\na,b", ','), owned(&[&[""], &["a", "b"]]));
    // A lone delimiter is two empty fields; trailing delimiters keep their field.
    assert_eq!(read_delimited(",", ','), owned(&[&["", ""]]));
    assert_eq!(read_delimited("a,,\n,", ','), owned(&[&["a", "", ""], &["", ""]]));
    // A quote inside an unquoted field is literal; text after a closing quote is kept.
    assert_eq!(read_delimited("a\"b,\"c\"d,\"\"\"\"", ','), owned(&[&["a\"b", "cd", "\""]]));
    // An open quote swallows delimiters and line breaks to the end.
    assert_eq!(read_delimited("\"a,b\nc", ','), owned(&[&["a,b\nc"]]));
    assert_eq!(read_delimited("\"", ','), owned(&[&[""]]));
    // The byte-order mark is dropped only at the very start.
    assert_eq!(read_delimited("\u{feff}", ','), Vec::<Vec<String>>::new());
    assert_eq!(read_delimited("\u{feff}\"a\"\n\u{feff}b", ','), owned(&[&["a"], &["\u{feff}b"]]));
    // The other delimiter is ordinary text.
    assert_eq!(read_delimited("a,b\tc", '\t'), owned(&[&["a,b", "c"]]));
    assert_eq!(read_delimited("é;ü;\"ß;\"", ';'), owned(&[&["é", "ü", "ß;"]]));
    // Line breaks alone are no rows at all.
    assert!(read_delimited("\n\r\n\r", ',').is_empty());
}

#[test]
fn a_leading_mark_in_the_first_field_is_data() {
    let rows = owned(&[&["\u{feff}a", "b"], &["\u{feff}c", "d"]]);
    let text = write_delimited(rows.clone(), ',');
    assert_eq!(text, "\"\u{feff}a\",b\n\u{feff}c,d\n");
    assert_eq!(read_delimited(&text, ','), rows);
}

#[test]
fn writer_quotes_only_where_needed_and_round_trips() {
    let rows = owned(&[
        &["\"", "\"\"", "a\rb", "\r\n", ",", "\t"],
        &[" ", "x ", " x", "\"lead", "trail\"", "mid\"dle"],
        &["", "é", "日本", "a\u{feff}", "\u{a0}", "-"],
    ]);
    for delimiter in [',', '\t', ';', '|'] {
        let text = write_delimited(rows.clone(), delimiter);
        assert_eq!(read_delimited(&text, delimiter), rows, "{delimiter:?}");
    }
    assert_eq!(write_delimited(owned(&[&["a", "b c", "d\te"]]), ','), "a,b c,d\te\n");
    assert_eq!(write_delimited(owned(&[&["a,b", "c"]]), '\t'), "a,b\tc\n");
    assert_eq!(write_delimited(Vec::<Vec<String>>::new(), ','), "");
    // Writing what was read and reading it again changes nothing.
    let messy = "a, b ,\"c\"\"\"\r\n\"x\ny\",,\r1";
    let once = read_delimited(messy, ',');
    assert_eq!(read_delimited(&write_delimited(once.clone(), ','), ','), once);
}

#[test]
fn large_input_reads_without_loss() {
    let mut text = String::new();
    for row in 0..50_000 {
        text.push_str(&format!("{row},\"v,{row}\"\r\n"));
    }
    let rows = read_delimited(&text, ',');
    assert_eq!(rows.len(), 50_000);
    assert_eq!(rows[49_999], ["49999", "v,49999"]);
    let wide = vec!["x"; 5_000].join("\t");
    assert_eq!(read_delimited(&wide, '\t')[0].len(), 5_000);
    let long = "y".repeat(2 << 20);
    assert_eq!(read_delimited(&format!("\"{long}"), ',')[0][0].len(), 2 << 20);
}

#[test]
fn inference_picks_the_narrowest_type() {
    use ColumnType::*;
    let cases: [(&[&str], ColumnType); 20] = [
        (&[], Text),
        (&["", "  ", "\t"], Text),
        (&["1", "0", ""], Int),
        (&["1", "yes"], Bool),
        (&["TRUE", "No", " false "], Bool),
        (&[" 7 ", "-3", "+4"], Int),
        (&["9223372036854775807"], Int),
        // Past 64 bits an integer stays exact: a decimal, or text.
        (&["9223372036854775808", "1"], Decimal),
        (&["-9223372036854775809", "2.5"], Decimal),
        (&["9223372036854775808", "1e3"], Text),
        (&["1234567890123456789012345678901234567890"], Text),
        (&["1", "2.5", "1e3"], Float),
        // Words a float parser takes are text.
        (&["nan", "inf", "Infinity"], Text),
        (&["1.5", "-inf"], Text),
        (&["NaN"], Text),
        (&["2024-02-29", ""], Date),
        (&["2023-02-29"], Text),
        (&["2024-01-01T00:00", "2024-01-01 10:30:15.5Z"], DateTime),
        (&["2024-01-01", "2024-01-01T00:00"], Text),
        (&["1", "x"], Text),
    ];
    for (fields, expected) in cases {
        assert_eq!(infer_type(fields.iter().copied()), expected, "{fields:?}");
    }
}

#[test]
fn import_names_pads_cuts_and_limits() {
    // Header only: text columns and no rows. Blank titles are numbered.
    let table = import_delimited("\u{feff} A ,,\"\"\r\n", ',', Limits::default()).unwrap();
    let titles: Vec<&str> = table.specs().iter().map(|spec| spec.title.as_str()).collect();
    assert_eq!(titles, ["A", "Column 2", "Column 3"]);
    assert!(table.specs().iter().all(|spec| spec.ty == ColumnType::Text));
    assert_eq!(table.len(), 0);

    // Short rows are padded, and fields past the header get columns
    // of their own, titled by position.
    let table =
        import_delimited("n,d\n1\n2,2024-01-01,extra\n,,\n3,,x,y\n", ',', Limits::default())
            .unwrap();
    let titles: Vec<&str> = table.specs().iter().map(|spec| spec.title.as_str()).collect();
    assert_eq!(titles, ["n", "d", "Column 3", "Column 4"]);
    assert_eq!((table.specs()[0].ty, table.specs()[1].ty), (ColumnType::Int, ColumnType::Date));
    assert_eq!(table.len(), 4);
    assert_eq!(table.row(0), [Value::Int(1), Value::Null, Value::Null, Value::Null]);
    assert_eq!(
        table.row(1),
        [Value::Int(2), Value::Date(19_723), Value::text("extra"), Value::Null]
    );
    assert_eq!(table.row(2), [Value::Null, Value::Null, Value::Null, Value::Null]);
    assert_eq!(table.row(3), [Value::Int(3), Value::Null, Value::text("x"), Value::text("y")]);

    // Same titles get distinct column IDs.
    let table = import_delimited("x,x\n1,a\n", ',', Limits::default()).unwrap();
    assert_ne!(table.specs()[0].id, table.specs()[1].id);

    // Columns past the limit refuse the import, from the header or
    // from a longer line; the row limit is exact.
    let limits = Limits { rows: 2, columns: 2, ..Limits::default() };
    let refused = import_delimited("a,b,c\n1,2,3\n4,5,6\n", ',', limits.clone()).unwrap_err();
    assert_eq!(refused, SourceError::Limit("columns"));
    let refused = import_delimited("a,b\n1,2,3\n", ',', limits.clone()).unwrap_err();
    assert_eq!(refused, SourceError::Limit("columns"));
    let table = import_delimited("a,b\n1,2\n4,5\n", ',', limits).unwrap();
    assert_eq!((table.specs().len(), table.len()), (2, 2));
    assert_eq!(table.row(1), [Value::Int(4), Value::Int(5)]);
    let none = Limits { rows: 0, ..Limits::default() };
    assert_eq!(import_delimited("a\n", ',', none.clone()).unwrap().len(), 0);
    assert_eq!(import_delimited("a\n1\n", ',', none).unwrap_err(), SourceError::Limit("rows"));
    let no_columns = Limits { columns: 0, ..Limits::default() };
    let refused = import_delimited("a,b\n1,2\n", ',', no_columns.clone()).unwrap_err();
    assert_eq!(refused, SourceError::Limit("columns"));
    assert_eq!(import_delimited("\n\n", ',', no_columns).unwrap().specs().len(), 0);

    // A cell over the size limit refuses the import; one at the limit is kept.
    let small = Limits { cell_bytes: 4, ..Limits::default() };
    assert_eq!(
        import_delimited("a\nabcd\n", ',', small.clone()).unwrap().get(0, 0),
        Value::text("abcd")
    );
    assert_eq!(
        import_delimited("a\nabcde\n", ',', small).unwrap_err(),
        SourceError::Limit("cell size")
    );

    // Only line breaks, or only a mark, is an empty table.
    for empty in ["\n\n", "\u{feff}", "\r\n"] {
        let table = import_delimited(empty, ',', Limits::default()).unwrap();
        assert_eq!((table.specs().len(), table.len()), (0, 0), "{empty:?}");
    }
}

fn sheet() -> (MemorySource, Vec<ColumnSpec>) {
    let table = import_delimited("n,t,b\n1,a,yes\n2,b,no\n", ',', Limits::default()).unwrap();
    let all = table.specs().to_vec();
    (MemorySource::new(table), all)
}

#[test]
fn paste_clips_to_the_target_columns_and_grows_rows() {
    let (mut source, all) = sheet();
    let rows = [source.table().row_id(1).unwrap()];
    // Nothing pasted, or nowhere to paste: no edits.
    assert_eq!(paste_edits(&[], &rows, &all, &all), Ok(vec![]));
    assert_eq!(paste_edits(&owned(&[&["1"]]), &rows, &[], &[]).unwrap(), Vec::<Edit>::new());

    // Fields past the last target column are dropped, even ones that would not parse.
    let fields = owned(&[&["x", "true", "junk"], &["y"], &["z", "0", "more", "junk"]]);
    let edits = paste_edits(&fields, &rows, &all[1..], &all).unwrap();
    assert_eq!(
        edits,
        [
            Edit::SetCell { row: rows[0], column: all[1].id.clone(), value: Value::text("x") },
            Edit::SetCell { row: rows[0], column: all[2].id.clone(), value: Value::Bool(true) },
            Edit::insert(vec![Value::Null, Value::text("y"), Value::Null]),
            Edit::insert(vec![Value::Null, Value::text("z"), Value::Bool(false)]),
        ]
    );
    source.apply(&edits).unwrap();
    let table = source.table();
    assert_eq!(table.len(), 4);
    assert_eq!(table.row(0), [Value::Int(1), Value::text("a"), Value::Bool(true)]);
    assert_eq!(table.row(1), [Value::Int(2), Value::text("x"), Value::Bool(true)]);
    assert_eq!(table.row(3), [Value::Null, Value::text("z"), Value::Bool(false)]);

    // With no target rows every line is a new row.
    let edits = paste_edits(&owned(&[&["5"], &[""]]), &[], &all[..1], &all).unwrap();
    assert_eq!(
        edits,
        [
            Edit::insert(vec![Value::Int(5), Value::Null, Value::Null]),
            Edit::insert(vec![Value::Null; 3]),
        ]
    );
}

#[test]
fn paste_adds_a_row_only_when_a_field_reaches_an_editable_column() {
    let (source, mut all) = sheet();
    all[1].editable = false;
    let rows = [source.table().row_id(1).unwrap()];
    let fields = read_delimited("x\ny\nz\n", '\t');
    assert!(paste_edits(&fields, &rows, &all[1..2], &all).unwrap().is_empty());

    // Only the last line reaches the editable column. An explicit blank still counts.
    let fields = owned(&[&["x"], &["y"], &["z", ""]]);
    let edits = paste_edits(&fields, &rows, &all[1..], &all).unwrap();
    assert_eq!(edits, [Edit::insert(vec![Value::Null; 3])]);
}

#[test]
fn paste_skips_read_only_columns_but_keeps_alignment() {
    let (source, mut all) = sheet();
    all[1].editable = false;
    let rows = [source.table().row_id(0).unwrap()];
    // The read-only column's field is skipped, not shifted onto its neighbour,
    // and is not parsed.
    let edits = paste_edits(&owned(&[&["9", "ignored", "no"]]), &rows, &all, &all).unwrap();
    assert_eq!(
        edits,
        [
            Edit::SetCell { row: rows[0], column: all[0].id.clone(), value: Value::Int(9) },
            Edit::SetCell { row: rows[0], column: all[2].id.clone(), value: Value::Bool(false) },
        ]
    );
    all[0].editable = false;
    assert!(paste_edits(&owned(&[&["not a number", "x", "yes"]]), &rows, &all, &all).is_ok());
}

#[test]
fn a_bad_cell_anywhere_fails_the_whole_paste() {
    let (mut source, all) = sheet();
    let rows = [source.table().row_id(0).unwrap(), source.table().row_id(1).unwrap()];
    let before: Vec<Vec<Value>> = (0..2).map(|row| source.table().row(row)).collect();
    for fields in [
        owned(&[&["7", "ok", "yes"], &["8", "ok", "perhaps"]]),
        owned(&[&["7"], &["8"], &["9"], &["ten"]]),
        owned(&[&["1.5"]]),
    ] {
        let error = paste_edits(&fields, &rows, &all, &all).unwrap_err();
        assert_eq!(error.text, *fields.last().unwrap().last().unwrap());
    }
    let error = paste_edits(&owned(&[&["7", "ok", " perhaps "]]), &rows, &all, &all).unwrap_err();
    assert_eq!((error.expected, error.text.as_str()), (ColumnType::Bool, " perhaps "));

    // Edits that parse but that the source refuses leave the table as it was.
    let mut edits = paste_edits(&owned(&[&["7"], &["8"], &["9"]]), &rows, &all[..1], &all).unwrap();
    edits.push(Edit::SetCell { row: RowId(999), column: all[0].id.clone(), value: Value::Int(1) });
    assert_eq!(source.apply(&edits).unwrap_err(), SourceError::UnknownRow(RowId(999)));
    assert_eq!(source.table().len(), 2);
    let after: Vec<Vec<Value>> = (0..2).map(|row| source.table().row(row)).collect();
    assert_eq!(after, before);
}

#[test]
fn imported_amounts_show_the_places_they_were_written_with() {
    let csv = "amount\n1250.50\n320.00\n89.9\n2400\n610.25\n-0.5\n";
    let table = import_delimited(csv, ',', Limits::default()).unwrap();
    let spec = &table.specs()[0];
    // The values stay floats; only what is shown changes.
    assert_eq!(spec.ty, ColumnType::Float);
    assert_eq!(spec.format, Format::Number { decimals: 2, grouped: false });
    let shown: Vec<String> =
        (0..table.len()).map(|r| display_value(&table.get(r, 0), spec)).collect();
    assert_eq!(shown, ["1250.50", "320.00", "89.90", "2400.00", "610.25", "-0.50"]);
    // Export keeps the plain values.
    let out = export_delimited(&table, [0, 1, 2], &[0], ExportOptions::file());
    assert_eq!(out.text, "amount\n1250.5\n320\n89.9\n");

    // Order is that of the numbers, not of the text shown.
    let mut source = MemorySource::new(table);
    let query = ViewQuery {
        sort: vec![SortKey { column: ColumnId::new("c0"), direction: Direction::Descending }],
        ..Default::default()
    };
    let view = source.view(&query).unwrap();
    let order: Vec<usize> = view
        .rows
        .iter()
        .filter_map(|row| match row {
            ViewRow::Data { row, .. } => Some(*row as usize),
            _ => None,
        })
        .collect();
    assert_eq!(order, [3, 0, 4, 1, 2, 5]);

    // The widest field sets the places; plain notation only counts.
    let places = |fields: &[&str]| {
        let ty = infer_type(fields.iter().copied());
        (ty, infer_format(fields.iter().copied(), ty))
    };
    let number = |decimals| Format::Number { decimals, grouped: false };
    assert_eq!(places(&["1", "2.5", "1e3"]), (ColumnType::Float, number(1)));
    assert_eq!(places(&["1.5e3", "2.125", "+.5"]), (ColumnType::Float, number(3)));
    assert_eq!(places(&["1e3", "-2"]), (ColumnType::Float, Format::Plain));
    assert_eq!(places(&["1e3", "inf"]), (ColumnType::Text, Format::Plain));
    assert_eq!(places(&["9223372036854775808"]), (ColumnType::Decimal, Format::Plain));
    assert_eq!(places(&["12", "7"]), (ColumnType::Int, Format::Plain));
    assert_eq!(places(&["1.50", "x"]), (ColumnType::Text, Format::Plain));
    let long = format!("0.{}", "1".repeat(40));
    assert_eq!(places(&[long.as_str()]), (ColumnType::Float, number(15)));
    // Fifteen places show a float with no digit it does not hold.
    let tenth = import_delimited(&format!("a\n0.1\n{long}\n"), ',', Limits::default()).unwrap();
    assert_eq!(display_value(&tenth.get(0, 0), &tenth.specs()[0]), "0.100000000000000");

    // Import into declared columns infers a plain format, keeps a given one.
    let currency = Format::Currency { symbol: "$".into(), decimals: 0 };
    let declared = ColumnSpec::new("b", "B", ColumnType::Text).format(currency.clone());
    let options = ImportOptions::new(',').columns(vec![
        ImportColumn::at(0, ColumnSpec::new("a", "A", ColumnType::Text)).inferred(),
        ImportColumn::at(0, declared).inferred(),
    ]);
    let table = import_delimited_with("amount\n12.50\n3\n", &options).unwrap();
    assert_eq!(table.specs()[0].format, number(2));
    assert_eq!(table.specs()[1].format, currency);
    assert_eq!(display_value(&table.get(1, 0), &table.specs()[0]), "3.00");
}
