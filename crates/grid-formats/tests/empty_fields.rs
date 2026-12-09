// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A row whose only field is empty survives writing and reading back,
//! through export, copy and paste, and blank lines are read alike by
//! the reader, a paste and import.

use grid_core::*;
use grid_formats::*;

fn owned(rows: &[&[&str]]) -> Vec<Vec<String>> {
    rows.iter().map(|row| row.iter().map(|field| (*field).to_owned()).collect()).collect()
}

#[test]
fn a_row_with_one_empty_field_round_trips() {
    let rows = vec![vec!["a".to_owned()], vec![String::new()], vec!["b".to_owned()]];
    for delimiter in [',', '\t'] {
        let text = write_delimited(rows.clone(), delimiter);
        assert_eq!(read_delimited(&text, delimiter), rows);
    }
}

#[test]
fn a_lone_empty_field_is_written_quoted() {
    assert_eq!(write_delimited(owned(&[&["a"], &[""], &["b"]]), '\t'), "a\n\"\"\nb\n");
    assert_eq!(write_delimited(owned(&[&[""]]), ','), "\"\"\n");
    // Wider rows already keep their delimiters; a row of no fields is blank.
    assert_eq!(write_delimited(owned(&[&["", ""], &[]]), ','), ",\n\n");
    for rows in [
        owned(&[&[""]]),
        owned(&[&[""], &[""], &[""]]),
        owned(&[&[""], &["x"], &[""]]),
        owned(&[&["", ""], &[""], &["a", "b"], &[""]]),
    ] {
        for delimiter in [',', '\t', ';'] {
            let text = write_delimited(rows.clone(), delimiter);
            assert_eq!(read_delimited(&text, delimiter), rows, "{text:?}");
            let pasted = Pasted::read(&text, None).unwrap();
            if delimiter == '\t' {
                assert_eq!(pasted, Pasted::Text(rows.clone()), "{text:?}");
            }
        }
    }
}

fn one_column() -> Table {
    let mut table = Table::new(vec![ColumnSpec::new("n", "Note", ColumnType::Text)]);
    for value in [Value::text("a"), Value::Null, Value::text("b"), Value::Null] {
        table.push(&[value]).unwrap();
    }
    table
}

#[test]
fn an_exported_column_with_empty_cells_reads_back_row_for_row() {
    let table = one_column();
    let export = export_delimited(&table, 0..4, &[0], ExportOptions::file());
    assert_eq!(export.text, "Note\na\n\"\"\nb\n\"\"\n");
    let back = read_delimited(&export.text, ',');
    assert_eq!(back, owned(&[&["Note"], &["a"], &[""], &["b"], &[""]]));
    let imported = import_delimited(&export.text, ',', Limits::default()).unwrap();
    assert_eq!(imported.len(), 4);
    for row in 0..4 {
        assert_eq!(imported.get(row, 0), table.get(row, 0), "row {row}");
    }
}

#[test]
fn a_copied_column_with_empty_cells_pastes_onto_the_same_rows() {
    let table = one_column();
    let copy = ExportOptions { delimiter: '\t', headers: false, formatted: false };
    let text = export_delimited(&table, 0..4, &[0], copy).text;
    let pasted = Pasted::read(&text, None).unwrap();
    // The last row is empty and still pasted.
    assert_eq!((pasted.height(), pasted.width()), (4, 1));
    let Pasted::Text(fields) = pasted else { panic!("text") };
    let ids: Vec<RowId> = (0..4).map(|row| table.row_id(row).unwrap()).collect();
    let edits = paste_edits(&fields, &ids, table.specs(), table.specs()).unwrap();
    let landed: Vec<(RowId, Value)> = edits
        .into_iter()
        .map(|edit| match edit {
            Edit::SetCell { row, value, .. } => (row, value),
            other => panic!("not a cell edit: {other:?}"),
        })
        .collect();
    let want = [Value::text("a"), Value::Null, Value::text("b"), Value::Null];
    assert_eq!(landed, ids.iter().copied().zip(want).collect::<Vec<_>>());

    // One copied empty cell is one empty field, which a paste writes.
    let one = export_delimited(&table, [1], &[0], copy).text;
    assert_eq!(one, "\"\"\n");
    assert!(Pasted::read(&one, None).unwrap().is_single());
}

#[test]
fn blank_lines_are_read_alike_by_the_reader_a_paste_and_import() {
    // A column with empty cells as other programs copy it: blank lines.
    let column = "a\r\n\r\nb\r\n";
    assert_eq!(read_delimited(column, '\t'), owned(&[&["a"], &[""], &["b"]]));
    assert_eq!(Pasted::read(column, None).unwrap(), Pasted::Text(owned(&[&["a"], &[""], &["b"]])));
    let imported = import_delimited(&format!("Note\n{column}"), '\t', Limits::default()).unwrap();
    assert_eq!(imported.len(), 3);
    assert_eq!(imported.get(1, 0), Value::Null);
    // Wider text skips them everywhere.
    let wide = "a\t1\n\nb\t2\n";
    assert_eq!(read_delimited(wide, '\t'), owned(&[&["a", "1"], &["b", "2"]]));
    assert_eq!(Pasted::read(wide, None).unwrap().height(), 2);
    assert_eq!(
        import_delimited(&format!("x\ty\n{wide}"), '\t', Limits::default()).unwrap().len(),
        2
    );
    // A paste drops one blank last line, a line break too many, and
    // keeps a last line that holds an empty field.
    assert_eq!(Pasted::read("a\n\n", None).unwrap(), Pasted::Text(owned(&[&["a"]])));
    assert_eq!(Pasted::read("a\n\"\"\n", None).unwrap().height(), 2);
    assert_eq!(Pasted::read("a\tb\n\t\n", None).unwrap().height(), 2);
    // Line breaks alone are no rows.
    assert_eq!(Pasted::read("\n\n", None).unwrap().height(), 0);
    assert!(read_delimited("\r\n\n", '\t').is_empty());
}
