// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The demo's table: the playground's 100,000 customers, from the same
//! fixed seed, so every run sees the same rows.

use grid_core::{ColumnSpec, ColumnType, Table, Value};

pub const ROWS: usize = 100_000;
pub const CITIES: [&str; 7] =
    ["Rabat", "Tanger", "Toronto", "Miami", "Buffalo", "Lisbon", "Zürich"];

/// Columns: Customer, City, Orders, Revenue (some empty), Since, Active.
pub fn table() -> Table {
    let specs = vec![
        ColumnSpec::new("customer", "Customer", ColumnType::Text),
        ColumnSpec::new("city", "City", ColumnType::Text),
        ColumnSpec::new("orders", "Orders", ColumnType::Int),
        ColumnSpec::new("revenue", "Revenue", ColumnType::Float),
        ColumnSpec::new("since", "Since", ColumnType::Date),
        ColumnSpec::new("active", "Active", ColumnType::Bool),
    ];
    let mut table = Table::new(specs);
    for row in rows() {
        let _ = table.push(&row);
    }
    table
}

/// The rows themselves, for checks that count what the grid should show.
pub fn rows() -> impl Iterator<Item = [Value; 6]> {
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    (0..ROWS).map(move |index| {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let revenue = if seed.is_multiple_of(29) {
            Value::Null
        } else {
            Value::Float((seed >> 20) as f64 % 90_000.0 / 100.0)
        };
        [
            Value::text(&format!("Customer {:05}", index + 1)),
            Value::text(CITIES[(seed >> 8) as usize % CITIES.len()]),
            Value::Int((seed >> 16) as i64 % 400),
            revenue,
            Value::Date(17_000 + (seed >> 32) as i32 % 3_700),
            Value::Bool(!seed.is_multiple_of(3)),
        ]
    })
}
