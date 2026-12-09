// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The demo's steps (`examples/demo.rs`), taken by hand in the demo's
//! window: load the orders, sort, filter, select, edit, undo, and take the
//! changes to save.

use grid_core::{Change, Condition, Limits, Value};
use grid_formats::import_delimited;
use ui::Modifiers;

use crate::driver::{Driver, Setup, shift};
use crate::{ensure, same};

type Outcome = Result<(), String>;

/// The demo's data, as it reads it.
const ORDERS: &str = "\
order,customer,region,amount,placed,paid
1001,Amina,West,1250.50,2026-11-02,true
1002,Bruno,East,320.00,2026-11-03,false
1003,Chen,West,89.90,2026-11-03,true
1004,Dalia,North,2400.00,2026-11-05,true
1005,Emil,West,610.25,2026-11-07,false
1006,Farah,East,75.00,2026-11-08,true
1007,Goran,West,1480.00,2026-11-10,true
1008,Hana,North,505.10,2026-11-12,false
";

const CUSTOMER: usize = 1;
const REGION: usize = 2;
const AMOUNT: usize = 3;

/// The demo's orders in a window the demo's size.
pub fn setup() -> Setup {
    let table = import_delimited(ORDERS, ',', Limits::default())
        .unwrap_or_else(|_| grid_core::Table::new(Vec::new()));
    Setup { table, width: 900., height: 420. }
}

fn amounts(d: &mut Driver) -> Vec<f64> {
    let rows = d.rows();
    (0..rows).filter_map(|r| d.text(r, AMOUNT).replace(',', "").parse().ok()).collect()
}

pub fn demo(d: &mut Driver) -> Outcome {
    same!(d.rows(), 8, "orders loaded");
    let titles: Vec<String> = (0..6).map(|c| d.state(|s| s.header_text(c))).collect();
    same!(titles, ["order", "customer", "region", "amount", "placed", "paid"], "titles");
    // Amounts read with the places they were written with.
    let written: Vec<String> = (0..8).map(|r| d.text(r, AMOUNT)).collect();
    same!(written[0], "1250.50", "the first amount");
    ensure!(
        written.iter().all(|t| t.split_once('.').is_some_and(|(_, places)| places.len() == 2)),
        "amounts lost their two places: {written:?}"
    );

    let title = d.read(|v, _| v.header_point(AMOUNT)).ok_or("the amount title is not drawn")?;
    d.click_at(title, 1, Modifiers::none(), "click the amount title");
    d.click_at(title, 1, Modifiers::none(), "click the amount title again");
    let sorted = amounts(d);
    same!(sorted.len(), 8, "amounts read as numbers");
    ensure!(sorted.windows(2).all(|w| w[0] >= w[1]), "not largest first: {sorted:?}");

    let region = d.state(|s| s.table().specs()[REGION].id.clone());
    let west = d.host("filter the region to West", |s, cx| {
        s.try_column_filter(&region, Some(Condition::Equals(Value::text("West"))), cx)
    });
    ensure!(west.is_ok(), "the filter was refused: {west:?}");
    same!(d.rows(), 4, "orders in the West");
    same!(d.state(|s| s.status_text().rows), "4 of 8 rows", "the status bar");

    d.click_cell(0, AMOUNT, Modifiers::none())?;
    d.click_cell(2, AMOUNT, shift())?;
    let figures = d.state(|s| s.status_text().figures);
    let sum = figures.iter().find(|(name, _)| *name == "Sum").map(|(_, v)| v.clone());
    let wanted: f64 = amounts(d)[..3].iter().sum();
    let got: Option<f64> = sum.as_deref().and_then(|v| v.replace(',', "").parse().ok());
    ensure!(
        got.is_some_and(|g| (g - wanted).abs() < 0.005),
        "the sum of three amounts reads {sum:?}, wanted {wanted}"
    );

    d.click_cell(0, CUSTOMER, Modifiers::none())?;
    let name = d.text(0, CUSTOMER);
    d.key("f2 end");
    d.type_text(" K.");
    d.key("enter");
    same!(d.text(0, CUSTOMER), format!("{name} K."), "the renamed customer");
    let edited = d.state(|s| s.row_id(0)).ok_or("no first row")?;

    d.click_cell(1, AMOUNT, Modifiers::none())?;
    let amount = d.text(1, AMOUNT);
    d.type_text("abc");
    d.key("enter");
    ensure!(d.state(|s| s.editing().is_some()), "text was taken as an amount");
    d.key("escape");
    d.type_text("999.99");
    d.key("enter");
    let changed = d.text(1, AMOUNT).replace(',', "");
    ensure!(changed.starts_with("999.99"), "the amount reads {changed}");

    d.key("secondary-z");
    same!(d.text(1, AMOUNT), amount, "undo puts the amount back");
    same!(d.text(0, CUSTOMER), format!("{name} K."), "the rename stays");

    d.click_cell(0, CUSTOMER, Modifiers::none())?;
    d.action(Box::new(grid_gpui::ClearFilters));
    same!(d.rows(), 8, "every order again");
    let active = d.active();
    same!(d.state(|s| s.row_id(active.row)), Some(edited), "the edited row stays active");
    d.look("The demo's eight orders, largest amount first, the renamed customer's cell active.");

    let changes = d.state(|s| s.take_changes());
    let cells: Vec<String> = changes
        .iter()
        .filter_map(|c| match c {
            Change::Cell { column, new, .. } => Some(format!("{}={new:?}", column.as_str())),
            _ => None,
        })
        .collect();
    ensure!(
        cells.iter().any(|c| c.contains("K.")),
        "the rename is not among the changes to save: {cells:?}"
    );
    Ok(())
}
