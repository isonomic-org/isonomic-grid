// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_core::{ColumnFilter, ColumnSpec, ColumnType, Condition, FilterContext, Table, Value};
use grid_query::{Bitmap, RowFilter, matching, search as find};
use serde_json::{Value as Json, json};

fn table(input: &Json) -> Table {
    let mut table = Table::new(vec![ColumnSpec::new("s", "Text", ColumnType::Text)]);
    for row in input["rows"].as_array().unwrap() {
        table.push(&[row.as_str().map_or(Value::Null, Value::text)]).unwrap();
    }
    table
}

fn ids(table: &Table, hits: Bitmap) -> Json {
    let rows = hits.ones();
    json!(rows.iter().map(|&row| table.row_id(row as usize).unwrap().0).collect::<Vec<_>>())
}

replay::replay_fixtures!(
    "filter",
    matches => |input| {
        let table = table(input);
        let context = FilterContext { today: 0, utc_offset_minutes: 0, week_start: 0 };
        let condition = Condition::Contains(input["needle"].as_str().unwrap().to_owned());
        let column = ColumnFilter::new("s", condition);
        let filter = column.to_filter(&table.specs()[0], &context).unwrap();
        let hits = matching(&table, &filter).unwrap();
        let single = RowFilter::new(&table, &filter).unwrap();
        assert_eq!(hits, Bitmap::from_fn(table.len(), |row| single.matches(row)));
        Ok(ids(&table, hits))
    },
    search => |input| {
        let table = table(input);
        Ok(ids(&table, find(&table, input["needle"].as_str().unwrap(), &[0])))
    },
);
