// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The typed clipboard payload: values survive it exactly, a payload
//! that does not belong to its text or is malformed is passed over,
//! and values fit the columns they are pasted into.

use std::sync::Arc;

use grid_core::limits::MAX_EXPORT_ROWS;
use grid_core::{ColumnSpec, ColumnType, Decimal, Edit, Format, Limits, RowId, Value};
use grid_formats::{
    CLIP_KIND, Clip, ClipColumn, Pasted, clip_edits, clip_value, parse_value, write_delimited,
};

fn column(id: &str, ty: ColumnType) -> ClipColumn {
    ClipColumn::from(&ColumnSpec::new(id, id, ty))
}

fn every_kind() -> Clip {
    let mut columns = vec![
        column("b", ColumnType::Bool),
        column("i", ColumnType::Int),
        column("f", ColumnType::Float),
        column("d", ColumnType::Decimal),
        column("t", ColumnType::Text),
        column("day", ColumnType::Date),
        column("at", ColumnType::DateTime),
        column("span", ColumnType::Duration),
        column("one", ColumnType::Choice),
        column("many", ColumnType::Choices),
        column("ref", ColumnType::Ref),
        column("json", ColumnType::Json),
        column("raw", ColumnType::Bytes),
        column("own", ColumnType::Custom),
    ];
    columns[3].format = Format::Currency { symbol: "$".into(), decimals: 2 };
    for at in [8, 9] {
        columns[at].choices = vec!["Low".into(), "High; really".into()];
    }
    let big = Decimal { mantissa: i128::MAX, scale: 28 };
    let rows = vec![
        vec![
            Value::Bool(true),
            Value::Int(i64::MIN),
            Value::Float(0.1 + 0.2),
            Value::Decimal(Decimal { mantissa: 150, scale: 2 }),
            Value::text(""),
            Value::Date(i32::MIN),
            Value::DateTime(i64::MAX),
            Value::Duration(1),
            Value::Choice(1),
            Value::Choices(vec![1, 0]),
            Value::Ref(u64::MAX),
            Value::Json(Arc::from("{\"a\": [1, 2]}")),
            Value::Bytes(Arc::from(&[0u8, 255, 7][..])),
            Value::Custom(Arc::from(" kept as is ")),
        ],
        vec![
            Value::Null,
            Value::Int(-0),
            Value::Float(f64::NAN),
            Value::Decimal(big),
            Value::text("tab\there\nand \"quotes\""),
            Value::Date(0),
            Value::DateTime(-1),
            Value::Duration(i64::MIN),
            Value::Null,
            Value::Choices(Vec::new()),
            Value::Null,
            Value::Null,
            Value::Bytes(Arc::from(&[][..])),
            Value::Null,
        ],
        (0..14)
            .map(|at| match at {
                2 => Value::Float(f64::NEG_INFINITY),
                3 => Value::Decimal(Decimal { mantissa: -5, scale: 3 }),
                _ => Value::Null,
            })
            .collect(),
    ];
    Clip { columns, rows }
}

#[test]
fn every_value_comes_back_exactly() {
    let clip = every_kind();
    let text = "what was copied\twith it\n";
    let payload = clip.encode(text).expect("small enough");
    let back = Clip::decode(&payload, text).expect("reads back");
    assert_eq!(back.columns, clip.columns);
    for (row, (got, want)) in back.rows.iter().zip(&clip.rows).enumerate() {
        for (at, (got, want)) in got.iter().zip(want).enumerate() {
            let same = got == want || (got.class() == 1 && want.class() == 1);
            assert!(same, "row {row}, column {at}: {got:?} is not {want:?}");
            if let (Value::Float(got), Value::Float(want)) = (got, want) {
                assert_eq!(got.to_bits(), want.to_bits());
            }
        }
    }
    // Empty text is not null.
    assert_eq!(back.rows[0][4], Value::text(""));
    assert_eq!(back.rows[1][3], Value::Decimal(Decimal { mantissa: i128::MAX, scale: 28 }));
}

#[test]
fn a_payload_is_only_read_beside_its_own_text() {
    let clip = every_kind();
    let payload = clip.encode("a\tb\n").unwrap();
    assert!(Clip::decode(&payload, "a\tb\n").is_ok());
    assert!(Clip::decode(&payload, "a\tc\n").is_err(), "newer text, older payload");
    let pasted = Pasted::read("a\tc\n", Some(&payload)).unwrap();
    assert_eq!(pasted, Pasted::Text(vec![vec!["a".into(), "c".into()]]));
    let pasted = Pasted::read("a\tb\n", Some(&payload)).unwrap();
    assert!(pasted.is_typed());
    assert_eq!((pasted.height(), pasted.width()), (3, 14));
}

#[test]
fn malformed_payloads_fall_back_to_the_text() {
    let text = "1\n";
    let good =
        Clip { columns: vec![column("n", ColumnType::Int)], rows: vec![vec![Value::Int(1)]] }
            .encode(text)
            .unwrap();
    let mut hostile = vec![
        String::new(),
        "null".into(),
        "{".into(),
        "[1,2,3]".into(),
        "\u{0}\u{ffff}".into(),
        good.replace(CLIP_KIND, "something else"),
        good.replace("\"version\":1", "\"version\":2"),
        good.replace("{\"Int\":1}", "{\"Text\":\"1\"}"),
        good.replace("{\"Int\":1}", "{\"Int\":1},{\"Int\":2}"),
        good.replace("{\"Int\":1}", "{\"Float\":\"not a number at all\"}"),
        good.replace("[[{\"Int\":1}]]", "[]").replace("\"columns\":[", "\"columns\":[]"),
        "[".repeat(100_000),
    ];
    // A choice index the column does not have.
    let choice = Clip {
        columns: vec![ClipColumn { choices: vec!["a".into()], ..column("c", ColumnType::Choice) }],
        rows: vec![vec![Value::Choice(0)]],
    };
    hostile.push(choice.encode(text).unwrap().replace("{\"Choice\":0}", "{\"Choice\":9}"));
    for payload in &hostile {
        assert!(Clip::decode(payload, text).is_err(), "{payload:.80}");
        let pasted = Pasted::read(text, Some(payload)).expect("the text is still pasted");
        assert_eq!(pasted, Pasted::Text(vec![vec!["1".into()]]), "{payload:.80}");
    }
}

#[test]
fn text_past_the_paste_limit_is_refused() {
    let huge = "x".repeat(grid_core::limits::MAX_PASTE_BYTES + 1);
    assert!(Pasted::read(&huge, None).is_err());
    assert!(Clip::decode(&huge, "").is_err());
}

#[test]
fn values_fit_the_column_they_land_in() {
    let from = |ty| column("from", ty);
    let to = |ty| ColumnSpec::new("to", "To", ty);
    let fit = |value: Value, from_ty, to_ty| clip_value(&value, &from(from_ty), &to(to_ty));
    use ColumnType::*;
    assert_eq!(fit(Value::Int(3), Int, Float), Ok(Value::Float(3.0)));
    assert_eq!(fit(Value::Int(3), Int, Decimal), parse_value("3", &to(Decimal)));
    assert_eq!(fit(Value::Int(3), Int, Text), Ok(Value::text("3")));
    assert_eq!(fit(Value::Float(0.5), Float, Decimal), parse_value("0.5", &to(Decimal)));
    assert_eq!(fit(Value::Date(1), Date, Text), Ok(Value::text("1970-01-02")));
    assert_eq!(fit(Value::text("2024-02-29"), Text, Date), parse_value("2024-02-29", &to(Date)));
    assert!(fit(Value::text("soon"), Text, Date).is_err());
    assert!(fit(Value::Float(f64::NAN), Float, Int).is_err());
    assert_eq!(fit(Value::Null, Text, Int), Ok(Value::Null));
    // The same type keeps the value as it is, empty text included.
    assert_eq!(fit(Value::text(""), Text, Text), Ok(Value::text("")));
    let span = Value::Duration(123_456_789_123_456_789);
    assert_eq!(fit(span.clone(), Duration, Duration), Ok(span));
}

#[test]
fn choices_go_by_label() {
    let from = ClipColumn {
        choices: vec!["Low".into(), "Médium".into(), "High".into()],
        ..column("level", ColumnType::Choice)
    };
    let to = ColumnSpec::new("p", "P", ColumnType::Choice).choices(&["high", "medium", "low"]);
    assert_eq!(clip_value(&Value::Choice(1), &from, &to), Ok(Value::Choice(1)));
    assert_eq!(clip_value(&Value::Choice(0), &from, &to), Ok(Value::Choice(2)));
    let fewer = ColumnSpec::new("p", "P", ColumnType::Choice).choices(&["low"]);
    let missing = clip_value(&Value::Choice(2), &from, &fewer).unwrap_err();
    assert_eq!(missing.text, "High");
    let many = ColumnSpec::new("m", "M", ColumnType::Choices).choices(&["High", "Low"]);
    assert_eq!(clip_value(&Value::Choice(2), &from, &many), Ok(Value::Choices(vec![0])));
    let from_many = ClipColumn { ty: ColumnType::Choices, ..from.clone() };
    let value = Value::Choices(vec![2, 0]);
    assert_eq!(clip_value(&value, &from_many, &many), Ok(Value::Choices(vec![0, 1])));
    // Into text, a choice is its label.
    let text = ColumnSpec::new("t", "T", ColumnType::Text);
    assert_eq!(clip_value(&Value::Choice(1), &from, &text), Ok(Value::text("Médium")));
}

#[test]
fn edits_are_laid_out_as_a_text_paste_lays_them() {
    let clip = Clip {
        columns: vec![column("a", ColumnType::Decimal), column("b", ColumnType::Int)],
        rows: vec![
            vec![Value::Decimal(Decimal { mantissa: 1, scale: 1 }), Value::Int(1)],
            vec![Value::Null, Value::Int(2)],
        ],
    };
    let all = vec![
        ColumnSpec::new("x", "X", ColumnType::Decimal),
        ColumnSpec::new("y", "Y", ColumnType::Int).read_only(true),
    ];
    let edits = clip_edits(&clip, &[RowId(7)], &all, &all).unwrap();
    let decimal = Value::Decimal(Decimal { mantissa: 1, scale: 1 });
    assert_eq!(edits.len(), 2, "{edits:?}");
    assert_eq!(
        edits[0],
        Edit::SetCell { row: RowId(7), column: all[0].id.clone(), value: decimal }
    );
    // The second line has no row to land on and becomes a new row; the
    // read-only column is stepped over.
    assert_eq!(edits[1], Edit::insert(vec![Value::Null, Value::Null]));

    assert!(clip_edits(&clip, &[RowId(7)], &all[1..], &all).unwrap().is_empty());

    // The same shape as text gives the same layout.
    let text = write_delimited([vec!["0.1".to_owned(), "1".to_owned()]], '\t');
    let typed = Pasted::Typed(Clip { rows: clip.rows[..1].to_vec(), ..clip.clone() });
    let plain = Pasted::read(&text, None).unwrap();
    assert_eq!(typed.edits(&[RowId(7)], &all, &all), plain.edits(&[RowId(7)], &all, &all));
}

#[test]
fn one_value_fills_a_range() {
    let clip =
        Clip { columns: vec![column("n", ColumnType::Int)], rows: vec![vec![Value::Int(4)]] };
    let pasted = Pasted::Typed(clip);
    assert!(pasted.is_single());
    let Pasted::Typed(filled) = pasted.filled(2, 3) else { panic!("stays typed") };
    assert_eq!(filled.rows, vec![vec![Value::Int(4); 3]; 2]);
    assert_eq!(filled.columns.len(), 3);
    let empty = Pasted::Typed(Clip::default()).filled(2, 2);
    assert_eq!(empty.height(), 2);
}

const OUT_OF_BOUNDS: &str = "the payload's size is out of bounds";

#[test]
fn a_payload_past_the_caps_is_refused_while_it_is_read() {
    // More rows than one copy takes, followed by text that is not a
    // payload at all: reading stops at the cap, before the rest.
    let rows = MAX_EXPORT_ROWS + 1;
    let mut payload = String::with_capacity(rows * 3 + 32);
    payload.push_str("{\"rows\":[");
    for _ in 0..rows {
        payload.push_str("[],");
    }
    payload.push_str("not json");
    assert_eq!(Clip::decode(&payload, "").unwrap_err().to_string(), OUT_OF_BOUNDS);
    // A row wider than the column limit, and too many columns.
    let cells = |n: usize| "\"Null\",".repeat(n);
    let wide = format!("{{\"rows\":[[{}\"Null\"", cells(Limits::default().columns));
    assert_eq!(Clip::decode(&wide, "").unwrap_err().to_string(), OUT_OF_BOUNDS);
    let column = r#"{"id":"c","title":"","ty":"Text"},"#;
    let many = format!("{{\"columns\":[{}", column.repeat(Limits::default().columns + 1));
    assert_eq!(Clip::decode(&many, "").unwrap_err().to_string(), OUT_OF_BOUNDS);
    // At the caps the payload is read on, and refused for what it is.
    let at = format!("{{\"rows\":[[{}\"Null\"]],", cells(Limits::default().columns - 1));
    let error = Clip::decode(&at, "").unwrap_err().to_string();
    assert!(error.starts_with("not a cell payload"), "{error}");
}

#[test]
fn decimals_of_every_scale_survive_the_payload() {
    let decimals = column("d", ColumnType::Decimal);
    let rows: Vec<Vec<Value>> = [(1, 29), (i128::MAX, 38), (i128::MIN, 255), (-7, 255)]
        .into_iter()
        .map(|(mantissa, scale)| vec![Value::Decimal(Decimal { mantissa, scale })])
        .collect();
    let clip = Clip { columns: vec![decimals.clone()], rows: rows.clone() };
    let text = "copied\n";
    let back = Clip::decode(&clip.encode(text).unwrap(), text).expect("reads back");
    assert_eq!(back.rows, rows);
    let spec = decimals.spec();
    for row in &rows {
        assert_eq!(clip_value(&row[0], &decimals, &spec).as_ref(), Ok(&row[0]));
    }
}
