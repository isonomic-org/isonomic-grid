// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Replay recorded text comparisons and stable row IDs without a locale runtime.

use grid_core::{ColumnId, ColumnSpec, ColumnType, Direction, SortKey, Table, Value, ViewQuery};
use grid_query::{ViewRow, execute};
use serde_json::{Value as Json, json};

const CASES: &str = include_str!("../../../corpus/reference/sort-collation/cases.jsonl");

fn sorted_ids(input: &[Value]) -> Vec<u64> {
    let mut table = Table::new(vec![ColumnSpec::new("s", "Text", ColumnType::Text)]);
    for value in input {
        table.push(std::slice::from_ref(value)).unwrap();
    }
    let key = SortKey { column: ColumnId::new("s"), direction: Direction::Ascending };
    let query = ViewQuery { sort: vec![key], ..Default::default() };
    execute(&table, &query)
        .unwrap()
        .rows
        .iter()
        .map(|row| match row {
            ViewRow::Data { id, .. } => id.0,
            other => panic!("unexpected row {other:?}"),
        })
        .collect()
}

#[test]
fn recorded_text_order() {
    let mut previous = String::new();
    let mut counts = [0, 0];
    for line in CASES.lines() {
        let case: Json = serde_json::from_str(line).unwrap();
        let id = case["id"].as_str().unwrap();
        assert!(id > previous.as_str(), "duplicate or unordered case {id}");
        previous = id.to_owned();
        let fields = case["input"].as_array().unwrap();
        let input: Vec<_> = fields.iter().map(|s| Value::text(s.as_str().unwrap())).collect();
        let actual = match (case["fn"].as_str(), input.as_slice()) {
            (Some("compare"), [left, right]) => {
                counts[0] += 1;
                json!(grid_core::compare(left, right) as i8)
            }
            (Some("sort"), rows) => {
                counts[1] += 1;
                json!(sorted_ids(rows))
            }
            _ => panic!("unknown binding or invalid input in {id}"),
        };
        assert_eq!(actual, case["ok"], "{id}: {fields:?}");
    }
    assert_eq!(counts, [10, 2]);
}
