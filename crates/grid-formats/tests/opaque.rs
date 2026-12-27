// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! JSON and bytes cells: JSON checked when typed and shown on one
//! line, bytes shown short, both kept whole in their plain form.

use grid_core::*;
use grid_formats::*;

fn spec(ty: ColumnType) -> ColumnSpec {
    ColumnSpec::new("v", "V", ty)
}

#[test]
fn typed_json_must_be_json() {
    let json = spec(ColumnType::Json);
    assert_eq!(parse_value(" [1, 2] ", &json), Ok(Value::Json("[1, 2]".into())));
    for bad in ["{", "{'a': 1}", "[1,]", "hello"] {
        let error = parse_value(bad, &json).unwrap_err();
        assert_eq!(error.expected, ColumnType::Json, "{bad}");
    }
    let deep = format!("{}{}", "[".repeat(MAX_JSON_DEPTH + 1), "]".repeat(MAX_JSON_DEPTH + 1));
    assert!(parse_value(&deep, &json).is_err(), "too deep is refused, not walked");
}

#[test]
fn json_shows_on_one_line_and_keeps_its_plain_form() {
    let json = spec(ColumnType::Json);
    let value = Value::Json("{\n  \"name\": \"a b\",\n  \"tags\": [1, 2]\n}".into());
    assert_eq!(display_value(&value, &json), r#"{"name":"a b","tags":[1,2]}"#);
    assert_eq!(format_value(&value, &json), "{\n  \"name\": \"a b\",\n  \"tags\": [1, 2]\n}");
    // Held JSON that is not valid (from a source) still shows, on one line.
    assert_eq!(display_value(&Value::Json("{\n".into()), &json), "{ ");
}

#[test]
fn bytes_show_a_prefix_and_their_size_and_copy_whole() {
    let bytes = spec(ColumnType::Bytes);
    let short = Value::Bytes(vec![0xde, 0xad].into());
    assert_eq!(display_value(&short, &bytes), "dead");
    let long = Value::Bytes((0..=255).collect::<Vec<u8>>().into());
    assert_eq!(display_value(&long, &bytes), "0001020304050607…, 256 bytes");
    let plain = format_value(&long, &bytes);
    assert_eq!(plain.len(), 512, "the plain form holds every byte");
    assert_eq!(parse_value(&plain, &bytes), Ok(long));
}
