// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Replay recorded text comparisons and stable row IDs without a locale runtime.

use grid_core::{ColumnId, ColumnSpec, ColumnType, Direction, SortKey, Table, Value, ViewQuery};
use grid_query::{ViewRow, execute};
use serde_json::{Value as Json, json};

fn texts(input: &Json) -> Vec<Value> {
    input.as_array().unwrap().iter().map(|s| Value::text(s.as_str().unwrap())).collect()
}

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

replay::replay_fixtures!(
    "sort-collation",
    compare => |input| {
        let pair = texts(input);
        assert_eq!(pair.len(), 2);
        Ok(json!(grid_core::compare(&pair[0], &pair[1]) as i8))
    },
    sort => |input| Ok(json!(sorted_ids(&texts(input)))),
);
