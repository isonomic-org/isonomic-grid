// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_core::{ColumnSpec, ColumnType, Value};
use grid_formats::{date_from_days, days_from_date, format_value, parse_value};
use serde_json::{Value as Json, from_value, json};

fn column(ty: ColumnType) -> ColumnSpec {
    ColumnSpec::new("d", "Date", ty)
}

fn parsed(input: &Json, ty: ColumnType) -> Result<Value, String> {
    parse_value(input.as_str().unwrap(), &column(ty)).map_err(|_| "RangeError".to_owned())
}

replay::replay_fixtures!(
    "format-date",
    to_days => |input| {
        let (y, m, d) = from_value(input.clone()).unwrap();
        Ok(json!(days_from_date(y, m, d).unwrap()))
    },
    from_days => |input| Ok(json!(date_from_days(from_value(input.clone()).unwrap()))),
    format => |input| {
        let date = Value::Date(from_value(input.clone()).unwrap());
        Ok(json!(format_value(&date, &column(ColumnType::Date))))
    },
    parse => |input| {
        let Value::Date(days) = parsed(input, ColumnType::Date)? else { panic!("expected date") };
        Ok(json!(days))
    },
    micros => |input| {
        let value = parsed(input, ColumnType::DateTime)?;
        let Value::DateTime(micros) = value else { panic!("expected date-time") };
        Ok(json!(micros))
    },
);
