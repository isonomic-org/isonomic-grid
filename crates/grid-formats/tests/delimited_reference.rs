// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_core::{Limits, Value};
use grid_formats::{import_delimited, read_delimited, write_delimited};
use serde_json::{from_value, json};

replay::replay_fixtures!(
    "delimited",
    read => |input| {
        let (delimiter, text): (char, String) = from_value(input.clone()).unwrap();
        Ok(json!(read_delimited(&text, delimiter)))
    },
    import_rows => |input| {
        let (delimiter, text): (char, String) = from_value(input.clone()).unwrap();
        let table = import_delimited(&text, delimiter, Limits::default()).unwrap();
        let titles: Vec<_> = table.specs().iter().map(|spec| &spec.title).collect();
        let mut rows = Vec::new();
        for index in 0..table.len() {
            let row = table.row(index);
            let cells: Vec<_> = row.iter().map(|cell| match cell {
                Value::Int(n) => json!({"$int": n.to_string()}),
                Value::Text(s) => json!(s.as_ref()),
                Value::Null => json!(null),
                other => panic!("unexpected imported cell {other:?}"),
            }).collect();
            rows.push(cells);
        }
        Ok(json!([titles, rows]))
    },
    write => |input| {
        let (delimiter, rows): (char, Vec<Vec<String>>) = from_value(input.clone()).unwrap();
        Ok(json!(write_delimited(rows, delimiter)))
    },
);
