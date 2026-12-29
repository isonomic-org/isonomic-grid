// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_core::{ColumnSpec, ColumnType, Value};
use grid_formats::{format_value, parse_value};
use serde_json::json;

fn column() -> ColumnSpec {
    ColumnSpec::new("n", "Number", ColumnType::Float)
}

replay::replay_fixtures!(
    "format-number",
    format => |input| {
        let number = input.as_str().unwrap().trim().parse::<f64>().unwrap();
        Ok(json!(format_value(&Value::Float(number), &column())))
    },
    parse => |input| {
        let value = parse_value(input.as_str().unwrap(), &column()).unwrap();
        let Value::Float(n) = value else { panic!("expected a float") };
        Ok(json!(format!("{:016x}", n.to_bits())))
    },
);
