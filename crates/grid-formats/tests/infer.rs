// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Inference with options, the import preview, and columns generated
//! from keyed records.

use grid_core::{ColumnType, Limits, Value};
use grid_formats::{
    InferOptions, has_leading_zeros, infer_column, preview_delimited, table_from_records,
    unique_titles,
};

fn ty(fields: &[&str], options: &InferOptions) -> ColumnType {
    infer_column(fields.iter().copied(), options).ty
}

#[test]
fn narrowest_type_under_default_options() {
    let o = InferOptions::new();
    assert_eq!(ty(&["1", "2", ""], &o), ColumnType::Int);
    assert_eq!(ty(&["1", "2.5"], &o), ColumnType::Float);
    assert_eq!(ty(&["yes", "no"], &o), ColumnType::Bool);
    assert_eq!(ty(&["1", "x"], &o), ColumnType::Text);
    assert_eq!(ty(&["", " "], &o), ColumnType::Text);
    // "1" and "0" only: integers are tried before yes-or-no.
    assert_eq!(ty(&["1", "0", "1"], &o), ColumnType::Int);
}

#[test]
fn leading_zeros_stay_text_unless_turned_off() {
    let o = InferOptions::new();
    assert_eq!(ty(&["007", "008"], &o), ColumnType::Text);
    assert_eq!(ty(&["0", "10", "0.5"], &o), ColumnType::Float);
    assert_eq!(ty(&["0", "10"], &o), ColumnType::Int);
    assert_eq!(ty(&["007", "8"], &o.clone().keep_leading_zeros(false)), ColumnType::Int);
    assert!(has_leading_zeros("-01") && has_leading_zeros("00.5"));
    assert!(!has_leading_zeros("0") && !has_leading_zeros("0.5") && !has_leading_zeros("0x"));
}

#[test]
fn choices_only_when_asked() {
    let fields = ["red", "Red", "blue", "red", "blue", "green"];
    assert_eq!(ty(&fields, &InferOptions::new()), ColumnType::Text);
    let inferred = infer_column(fields.iter().copied(), &InferOptions::new().choices(5));
    assert_eq!(inferred.ty, ColumnType::Choice);
    assert_eq!(inferred.choices, vec!["blue", "green", "red"]);
    // Too many distinct values, or as many as fields: text.
    assert_eq!(ty(&fields, &InferOptions::new().choices(2)), ColumnType::Text);
    assert_eq!(ty(&["a", "b"], &InferOptions::new().choices(5)), ColumnType::Text);
}

#[test]
fn sample_is_bounded() {
    let mut fields = vec!["1"; 50];
    fields.push("x");
    assert_eq!(ty(&fields, &InferOptions::new().sample_rows(50)), ColumnType::Int);
    assert_eq!(ty(&fields, &InferOptions::new().sample_rows(51)), ColumnType::Text);
    assert_eq!(ty(&fields, &InferOptions::new().sample_rows(0)), ColumnType::Int);
}

#[test]
fn titles_blank_and_duplicate() {
    assert_eq!(unique_titles(&[Some(""), Some("a")]), vec!["Column 1", "a"]);
    assert_eq!(
        unique_titles(&[Some("Name"), Some("name"), Some("NAME"), None]),
        vec!["Name", "name 2", "NAME 3", "Column 4"]
    );
    assert_eq!(unique_titles(&[Some("a 2"), Some("a"), Some("a")]), vec!["a 2", "a", "a 3"]);
}

#[test]
fn preview_then_load_with_a_changed_type() {
    let text = "id,code,,code\n1,007,x,5\n2,008,y,6\n";
    let mut preview = preview_delimited(text, ',', &InferOptions::new(), Limits::default());
    let titles: Vec<&str> = preview.columns.iter().map(|c| c.spec.title.as_str()).collect();
    assert_eq!(titles, vec!["id", "code", "Column 3", "code 2"]);
    let ids: Vec<&str> = preview.columns.iter().map(|c| c.spec.id.as_str()).collect();
    assert_eq!(ids, vec!["c0", "c1", "c2", "c3"]);
    assert_eq!(preview.columns[1].inferred, ColumnType::Text);
    assert_eq!(preview.columns[3].inferred, ColumnType::Int);
    assert_eq!((preview.rows, preview.sampled, preview.dropped), (2, 2, 0));
    assert!(preview.set_type(3, ColumnType::Text));
    assert!(!preview.set_type(9, ColumnType::Text));
    let loaded = preview.load(text, ',', Limits::default()).expect("loads");
    assert!(loaded.downgraded.is_empty());
    let t = &loaded.table;
    assert_eq!(t.specs()[3].ty, ColumnType::Text);
    assert_eq!(t.get(0, 1), Value::text("007"));
    assert_eq!(t.get(1, 3), Value::text("6"));
    assert_eq!(t.get(1, 0), Value::Int(2));
}

#[test]
fn a_late_field_downgrades_an_inferred_column_with_a_count() {
    let mut text = String::from("n,m\n");
    for i in 0..100 {
        text.push_str(&format!("{i},{i}\n"));
    }
    text.push_str("late,late\nlater,later\n");
    let options = InferOptions::new().sample_rows(10);
    let mut preview = preview_delimited(&text, ',', &options, Limits::default());
    assert_eq!(preview.sampled, 10);
    assert_eq!(preview.columns[0].inferred, ColumnType::Int);
    preview.set_type(1, ColumnType::Int);
    let loaded = preview.load(&text, ',', Limits::default()).expect("loads");
    assert_eq!(loaded.downgraded.len(), 2);
    let first = &loaded.downgraded[0];
    assert_eq!((first.from, first.to, first.fields), (ColumnType::Int, ColumnType::Text, 2));
    let second = &loaded.downgraded[1];
    assert_eq!((second.to, second.fields), (ColumnType::Int, 2));
    assert_eq!(loaded.table.get(100, 0), Value::text("late"));
    assert_eq!(loaded.table.get(5, 0), Value::text("5"));
    assert_eq!(loaded.table.get(100, 1), Value::Null);
    assert_eq!(loaded.table.get(5, 1), Value::Int(5));
}

#[test]
fn preview_drops_columns_past_the_limit() {
    let header: Vec<String> = (0..3_000).map(|i| format!("h{i}")).collect();
    let text = format!("{}\n", header.join(","));
    let limits = Limits { columns: 2_000, ..Limits::default() };
    let preview = preview_delimited(&text, ',', &InferOptions::new(), limits.clone());
    assert_eq!((preview.columns.len(), preview.dropped), (2_000, 1_000));
    let loaded = preview.load(&text, ',', limits).expect("loads");
    assert_eq!(loaded.table.specs().len(), 2_000);
    let huge = format!("{}\n1\n", "x".repeat(10 << 20));
    let preview = preview_delimited(&huge, ',', &InferOptions::new(), Limits::default());
    assert_eq!(preview.columns.len(), 1);
}

#[test]
fn records_generate_columns() {
    let records = vec![
        vec![("name", Value::text("a")), ("n", Value::Int(1)), ("x", Value::Int(1))],
        vec![("n", Value::Float(2.5)), ("name", Value::text("b")), ("x", Value::Bool(true))],
        vec![("", Value::Int(3)), ("Name", Value::Null)],
    ];
    let t = table_from_records(&records, Limits::default()).expect("builds");
    let specs = t.specs();
    let shape: Vec<(&str, &str, ColumnType)> =
        specs.iter().map(|s| (s.id.as_str(), s.title.as_str(), s.ty)).collect();
    assert_eq!(
        shape,
        vec![
            ("c0", "name", ColumnType::Text),
            ("c1", "n", ColumnType::Float),
            ("c2", "x", ColumnType::Text),
            ("c3", "Column 4", ColumnType::Int),
            ("c4", "Name 2", ColumnType::Text),
        ]
    );
    assert_eq!(t.get(0, 1), Value::Float(1.0));
    assert_eq!(t.get(0, 2), Value::text("1"));
    assert_eq!(t.get(2, 0), Value::Null);
    assert_eq!(t.get(2, 3), Value::Int(3));
    assert_eq!(t.get(2, 4), Value::Null);
    assert_eq!(t.len(), 3);
    let empty = table_from_records(&[], Limits::default()).expect("builds");
    assert_eq!((empty.specs().len(), empty.len()), (0, 0));
    let wide: Vec<(String, Value)> = (0..3).map(|i| (format!("k{i}"), Value::Int(i))).collect();
    let wide = vec![wide.iter().map(|(k, v)| (k.as_str(), v.clone())).collect::<Vec<_>>()];
    let limits = Limits { columns: 2, ..Limits::default() };
    assert!(table_from_records(&wide, limits).is_err());
}

#[test]
fn a_preview_of_a_heads_whole_records_infers_as_the_whole_text_does() {
    use grid_formats::{preview_delimited, preview_delimited_head, whole_records};
    // 200,000 rows: about 4 MB, of which the head is the first 64 KB.
    let mut text = String::from("id,name,joined\n");
    for n in 0..200_000 {
        text.push_str(&format!("{n},\"name, {n}\",2026-01-{:02}\n", n % 28 + 1));
    }
    let mut cut = 64 * 1024;
    while !text.is_char_boundary(cut) {
        cut -= 1;
    }
    let options = InferOptions::new();
    let head = preview_delimited_head(&text[..cut], false, ',', &options, Limits::default());
    let whole = preview_delimited(&text, ',', &options, Limits::default());
    let types = |preview: &grid_formats::ImportPreview| {
        preview.columns.iter().map(|column| column.spec.ty).collect::<Vec<_>>()
    };
    assert_eq!(types(&head), types(&whole));
    assert!(!head.rows_known && whole.rows_known);
    assert!(head.rows > 1_000 && head.rows < whole.rows);
    // The head ends after a whole record, never inside a quoted field.
    let records = whole_records(&text[..cut]);
    assert!(records.ends_with('\n') && records.len() <= cut);
    // A head given as the whole text is the whole preview.
    let all = preview_delimited_head(&text, true, ',', &options, Limits::default());
    assert_eq!(all, whole);
    // The preview's types load the whole text.
    let loaded = head.load(&text, ',', Limits::default()).unwrap();
    assert_eq!(loaded.table.len(), 200_000);
    assert!(loaded.downgraded.is_empty());
}

#[test]
fn a_head_with_no_whole_record_previews_nothing_and_never_panics() {
    use grid_formats::{preview_delimited_head, whole_records};
    for head in ["", "a,b", "a,\"b\nc", "\"\"\"\n", "é\"", "x\r\n"] {
        let records = whole_records(head);
        assert!(head.starts_with(records));
        let preview =
            preview_delimited_head(head, false, ',', &InferOptions::new(), Limits::default());
        assert!(!preview.rows_known);
    }
    assert_eq!(whole_records("a,\"b\nc"), "", "the break is inside quotes");
    assert_eq!(whole_records("\"\"\"\n"), "", "an escaped quote leaves the field open");
    assert_eq!(whole_records("x\r\n"), "x\r\n");
}
