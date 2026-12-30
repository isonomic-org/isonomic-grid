// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_formats::{read_delimited, write_delimited};
use serde_json::{from_value, json};

replay::replay_fixtures!(
    "delimited",
    read => |input| {
        let (delimiter, text): (char, String) = from_value(input.clone()).unwrap();
        Ok(json!(read_delimited(&text, delimiter)))
    },
    write => |input| {
        let (delimiter, rows): (char, Vec<Vec<String>>) = from_value(input.clone()).unwrap();
        Ok(json!(write_delimited(rows, delimiter)))
    },
);
