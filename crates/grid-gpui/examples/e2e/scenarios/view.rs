// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Load, scrolling and virtualization, sort, filter, search, find and
//! grouping.

use grid_core::{ColumnId, Condition, Value};
use grid_interact::Cell;
use ui::Modifiers;

use crate::data::{self, ROWS};
use crate::driver::Driver;
use crate::{ensure, same};

type Outcome = Result<(), String>;

/// The cells drawn stay a screen's worth, however many rows there are.
fn bounded(d: &mut Driver) -> Outcome {
    let rows = d.read(|v, _| v.visible_rows());
    let painted = d.read(|v, _| v.painted_cells());
    let columns = d.state(|s| s.column_count());
    ensure!(rows.len() < 40, "{} rows are laid out for one screen", rows.len());
    ensure!(
        painted <= (rows.len() + 1) * columns,
        "{painted} cells painted for {} rows of {columns} columns",
        rows.len()
    );
    Ok(())
}

pub fn load(d: &mut Driver) -> Outcome {
    same!(d.rows(), ROWS, "rows in the view");
    let titles: Vec<String> = (0..6).map(|c| d.state(|s| s.header_text(c))).collect();
    same!(titles, ["Customer", "City", "Orders", "Revenue", "Since", "Active"], "titles");
    same!(d.text(0, 0), "Customer 00001", "the first cell");
    same!(d.text(ROWS - 1, 0), "Customer 100000", "the last row's first cell");
    let status = d.state(|s| s.status());
    same!(status.rows.total, ROWS, "rows the status bar counts");
    ensure!(!status.rows.filtered, "nothing is filtered on load");
    same!(d.active(), Cell { row: 0, column: 0 }, "the active cell on load");
    bounded(d)?;
    d.look("The grid shows six titled columns of customer rows and a status bar of 100,000 rows.");
    Ok(())
}

pub fn scroll(d: &mut Driver) -> Outcome {
    let before = d.pixels();
    d.wheel(0., 4_000.);
    let rows = d.read(|v, _| v.visible_rows());
    ensure!(rows.start > 50, "after a 4,000 px wheel the first row laid out is {}", rows.start);
    bounded(d)?;
    if let (Some(before), Some(after)) = (before, d.pixels()) {
        ensure!(before.rgba != after.rgba, "the frame did not change after scrolling");
    }
    d.key("secondary-end");
    same!(d.active(), Cell { row: ROWS - 1, column: 5 }, "the last cell");
    let rows = d.read(|v, _| v.visible_rows());
    ensure!(rows.contains(&(ROWS - 1)), "the last row is not laid out: {rows:?}");
    ensure!(d.read(|v, _| v.cell_bounds(ROWS - 1, 5)).is_some(), "the last cell is not drawn");
    bounded(d)?;
    d.look(
        "The last rows of the grid are shown, ending at Customer 100000, its last cell outlined.",
    );
    d.key("secondary-home");
    same!(d.read(|v, _| v.visible_rows()).start, 0, "back at the top");
    // A wheel past the end stops at the end.
    d.wheel(0., 1.0e9);
    ensure!(d.read(|v, _| v.visible_rows()).contains(&(ROWS - 1)), "a long wheel overshoots");
    bounded(d)
}

fn numbers(d: &mut Driver, column: usize, rows: usize) -> Vec<Option<f64>> {
    (0..rows).map(|row| d.text(row, column).replace(',', "").parse().ok()).collect()
}

pub fn sort(d: &mut Driver) -> Outcome {
    let header = d.read(|v, _| v.header_point(2)).ok_or("the Orders title is not drawn")?;
    d.click_at(header, 1, Modifiers::none(), "click the Orders title");
    same!(d.state(|s| s.sorted(2)), Some(grid_core::Direction::Ascending), "first click");
    let orders = numbers(d, 2, ROWS);
    ensure!(orders.iter().all(Option::is_some), "an Orders cell is not a number");
    let ascending = orders.windows(2).all(|w| w[0] <= w[1]);
    ensure!(ascending, "Orders is not in ascending order over the view");
    // Ties keep the rows' order: by row ID.
    for row in 1..2_000 {
        if d.text(row, 2) == d.text(row - 1, 2) {
            let (a, b) = (d.text(row - 1, 0), d.text(row, 0));
            ensure!(a < b, "rows {} and {row} tie on Orders but come as {a}, {b}", row - 1);
        }
    }
    d.click_at(header, 1, Modifiers::none(), "click the Orders title again");
    same!(d.state(|s| s.sorted(2)), Some(grid_core::Direction::Descending), "second click");
    let top = numbers(d, 2, 200);
    ensure!(top.windows(2).all(|w| w[0] >= w[1]), "Orders is not descending");
    d.look("The Orders title shows a downward arrow and the Orders column runs from high to low.");
    d.click_at(header, 1, Modifiers::none(), "click the Orders title a third time");
    same!(d.state(|s| s.sorted(2)), None, "third click");
    same!(d.text(0, 0), "Customer 00001", "the rows' own order again");

    // Empty revenue sorts last both ways.
    let nulls = data::rows().filter(|r| r[3] == Value::Null).count();
    ensure!(nulls > 0, "the demo has no empty revenue");
    let revenue = d.read(|v, _| v.header_point(3)).ok_or("the Revenue title is not drawn")?;
    for (clicks, way) in [(1, "ascending"), (2, "descending")] {
        if clicks == 1 {
            d.click_at(revenue, 1, Modifiers::none(), "click the Revenue title");
        } else {
            d.click_at(revenue, 1, Modifiers::none(), "click the Revenue title again");
        }
        same!(d.text(ROWS - 1, 3), "", "the last row, revenue {way}");
        same!(d.text(ROWS - nulls, 3), "", "the first empty revenue, {way}");
        ensure!(!d.text(ROWS - nulls - 1, 3).is_empty(), "a value after the nulls, {way}");
    }
    Ok(())
}

pub fn search(d: &mut Driver) -> Outcome {
    let zurich = data::rows().filter(|r| r[1] == Value::text("Zürich")).count();
    let closed = d.read(|v, _| v.bounds());
    d.key("secondary-f");
    d.type_text("zurich");
    same!(d.rows(), zurich, "rows holding \"zurich\", accents ignored");
    for row in 0..20 {
        same!(d.text(row, 1), "Zürich", "row {row}'s city");
    }
    // The bar takes a strip above the cells and covers none of them:
    // the first row's last cell, reached by keys, is in view below it.
    let open = d.read(|v, _| v.bounds());
    ensure!(open.top() > closed.top(), "the cells do not start below the search bar");
    let last = d.state(|s| s.column_count()) - 1;
    d.click_cell(5, 0, Modifiers::none())?;
    d.key("secondary-up secondary-right");
    same!(d.active(), Cell { row: 0, column: last }, "the first row's last cell");
    let cell =
        d.read(|v, _| v.cell_bounds(0, last)).ok_or("the first row's last cell is not drawn")?;
    ensure!(cell.top() >= open.top(), "the first row's last cell is under the bar: {cell:?}");
    d.cell_point(0, last)?;
    d.key("secondary-f");
    let status = d.state(|s| s.status());
    ensure!(status.rows.filtered, "the status bar does not say the rows are narrowed");
    d.look("A search bar holds \"zurich\"; every row shown is in Zürich; the status bar says how many of 100,000.");
    d.key("escape");
    same!(d.rows(), ROWS, "every row once the bar is closed");
    Ok(())
}

pub fn filter(d: &mut Driver) -> Outcome {
    d.click_cell(0, 2, Modifiers::none())?;
    d.key("alt-down");
    same!(d.read(|v, _| v.filter_menu_column()), Some(2), "the menu open on Orders");
    d.look("A filter menu is open under the Orders title, with a condition and a list of values.");
    d.key("escape");
    same!(d.read(|v, _| v.filter_menu_column()), None, "Escape closes the menu");
    same!(d.rows(), ROWS, "Escape changes nothing");

    let wanted = data::rows().filter(|r| matches!(r[2], Value::Int(n) if n >= 300)).count();
    let set = d.host("Orders at least 300", |s, cx| {
        s.set_column_filter(&ColumnId::new("orders"), Some(Condition::AtLeast(Value::Int(300))), cx)
    });
    ensure!(set, "the condition was refused");
    same!(d.rows(), wanted, "rows with at least 300 orders");
    let low = numbers(d, 2, wanted).into_iter().flatten().fold(f64::MAX, f64::min);
    ensure!(low >= 300., "a row with {low} orders is shown");
    same!(d.state(|s| s.status().rows.matched), wanted, "the status bar's count");
    // Text conditions ignore case and accents too.
    let mut city = Vec::new();
    d.host("City contains \"ZUR\"", |s, cx| {
        let condition = Some(Condition::Contains("ZUR".into()));
        city.push(s.set_column_filter(&ColumnId::new("city"), condition, cx));
    });
    ensure!(city == [true], "the text condition was refused");
    let both = data::rows()
        .filter(|r| matches!(r[2], Value::Int(n) if n >= 300) && r[1] == Value::text("Zürich"))
        .count();
    same!(d.rows(), both, "rows in Zürich with at least 300 orders");
    d.action(Box::new(grid_gpui::ClearFilters));
    same!(d.rows(), ROWS, "every row after clearing the filters");
    Ok(())
}

pub fn find(d: &mut Driver) -> Outcome {
    d.key("secondary-shift-f");
    d.type_text("customer 00042");
    d.key("enter");
    same!(d.active(), Cell { row: 41, column: 0 }, "the match");
    same!(d.rows(), ROWS, "find hides no row");
    d.key("escape");
    same!(d.active(), Cell { row: 41, column: 0 }, "the active cell stays on the match");
    // F3 goes on with the bar closed: there is only one match, so it
    // wraps to it.
    d.key("f3");
    same!(d.active(), Cell { row: 41, column: 0 }, "F3 with one match");
    Ok(())
}

pub fn group(d: &mut Driver) -> Outcome {
    let groups = data::CITIES.len();
    d.host("group by City", |s, cx| s.group_by(vec![ColumnId::new("city")], cx));
    same!(d.rows(), ROWS + groups, "every group open, with its rows");
    ensure!(d.state(|s| s.is_group(0)), "the first row is not a group");
    ensure!(!d.state(|s| s.is_group(1)), "the row under an open group is a group");
    d.look("Rows grouped by city: a group row with its count, then that city's customers.");
    let first = d.state(|s| s.plain_text(0, 0));
    let city = data::CITIES.iter().find(|c| first.contains(*c)).ok_or(format!("{first:?}"))?;
    let members = data::rows().filter(|r| r[1] == Value::text(city)).count();
    d.click_cell(0, 0, Modifiers::none())?;
    same!(d.rows(), ROWS + groups - members, "rows with {city} closed");
    ensure!(d.state(|s| s.is_group(1)), "the next row after a closed group is not a group");
    d.click_cell(0, 0, Modifiers::none())?;
    same!(d.rows(), ROWS + groups, "open again");
    d.host("no grouping", |s, cx| s.group_by(Vec::new(), cx));
    same!(d.rows(), ROWS, "every row ungrouped");
    Ok(())
}
