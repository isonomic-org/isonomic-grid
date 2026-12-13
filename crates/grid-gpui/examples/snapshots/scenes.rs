// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The scenes the reference images show: a table small enough to be
//! worked out on the window's thread, set up through the public API.

use grid_core::{ColumnId, ColumnSpec, ColumnType, Condition, Density, Table, Value};
use grid_gpui::{BuildFilter, GridState, GridView};
use grid_interact::Cell;
use ui::{Context, Window};

/// Every scene, by the name its image takes.
pub const SCENES: [&str; 10] = [
    "plain",
    "sorted",
    "grouped",
    "pinned",
    "filter-menu",
    "builder",
    "date-editor",
    "search",
    "row-boxes",
    "compact",
];

pub fn table() -> Table {
    let specs = vec![
        ColumnSpec::new("customer", "Customer", ColumnType::Text),
        ColumnSpec::new("city", "City", ColumnType::Text),
        ColumnSpec::new("orders", "Orders", ColumnType::Int),
        ColumnSpec::new("revenue", "Revenue", ColumnType::Float),
        ColumnSpec::new("since", "Since", ColumnType::Date),
        ColumnSpec::new("active", "Active", ColumnType::Bool),
    ];
    let cities = ["Rabat", "Tanger", "Toronto", "Miami", "Buffalo", "Lisbon", "Zürich"];
    let mut table = Table::new(specs);
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    for index in 0..400 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let revenue = if seed.is_multiple_of(29) {
            Value::Null
        } else {
            Value::Float((seed >> 20) as f64 % 90_000.0 / 100.0)
        };
        let row = [
            Value::text(&format!("Customer {:05}", index + 1)),
            Value::text(cities[(seed >> 8) as usize % cities.len()]),
            Value::Int((seed >> 16) as i64 % 400),
            revenue,
            Value::Date(17_000 + (seed >> 32) as i32 % 3_700),
            Value::Bool(!seed.is_multiple_of(3)),
        ];
        let _ = table.push(&row);
    }
    table
}

/// Sets the grid up for a scene before its first frame.
pub fn before(scene: &str, state: &mut GridState, cx: &mut Context<GridState>) {
    let at = |row, column| Cell { row, column };
    match scene {
        "sorted" => {
            state.sort_by(3, cx);
            state.sort_by(3, cx);
            state.click(at(2, 1), false, false, cx);
            state.click(at(5, 3), true, false, cx);
        }
        "grouped" => {
            state.group_by(vec![ColumnId::new("city")], cx);
            state.toggle_group(1, cx);
        }
        "pinned" => {
            for column in 1..6 {
                state.set_width(column, 16.0, cx);
            }
            state.pin_columns(1, 0, cx);
            state.pin_rows(1, 1, cx);
            state.scroll_to(250.0, 600.0, cx);
            state.click(at(23, 2), false, false, cx);
        }
        "filter-menu" | "builder" | "date-editor" => {
            let orders = Condition::AtLeast(Value::Int(100));
            state.set_column_filter(&ColumnId::new("orders"), Some(orders), cx);
            state.click(at(1, 2), false, false, cx);
            state.click(at(6, 3), true, false, cx);
            if scene == "date-editor" {
                state.click(at(2, 4), false, false, cx);
                state.begin_edit(None, cx);
            }
        }
        "search" => state.set_search("lisbon", cx),
        "row-boxes" => {
            state.set_row_checkboxes(true, cx);
            state.toggle_row_selected(1, false, cx);
            state.toggle_row_selected(3, false, cx);
        }
        "compact" => {
            state.set_density(Density::Compact, cx);
            state.click(at(4, 0), false, false, cx);
        }
        _ => {}
    }
}

/// Opens what a scene shows over the drawn grid.
pub fn after(scene: &str, grid: &mut GridView, window: &mut Window, cx: &mut Context<GridView>) {
    match scene {
        "filter-menu" => grid.open_filter_menu(1, window, cx),
        "builder" => window.dispatch_action(Box::new(BuildFilter), cx),
        "search" => window.dispatch_action(Box::new(grid_gpui::Search), cx),
        _ => {}
    }
}
