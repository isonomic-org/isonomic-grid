// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The selection and edits are held by row, not by position: they follow
//! their rows through a sort and a filter.

use grid_core::{ColumnId, Condition, Value};
use ui::Modifiers;

use crate::driver::Driver;
use crate::{ensure, same};

type Outcome = Result<(), String>;

pub fn stable(d: &mut Driver) -> Outcome {
    d.click_cell(5, 0, Modifiers::none())?;
    same!(d.text(5, 0), "Customer 00006", "the row clicked");
    let header = d.read(|v, _| v.header_point(2)).ok_or("no header")?;
    d.click_at(header, 1, Modifiers::none(), "click the Orders title");
    let active = d.active();
    same!(d.text(active.row, 0), "Customer 00006", "the active cell after the sort");

    // An edit made while sorted is undone on its own row.
    let row = active.row;
    let before = d.text(row, 3);
    d.key("right right right");
    d.type_text("1.5");
    d.key("enter");
    let edited = (0..d.rows()).find(|&r| d.text(r, 0) == "Customer 00006");
    let edited = edited.ok_or("the edited row is gone")?;
    same!(d.text(edited, 3), "1.5", "the edited revenue");
    d.click_at(header, 1, Modifiers::none(), "click the Orders title again");
    d.key("secondary-z");
    let back = (0..d.rows()).find(|&r| d.text(r, 0) == "Customer 00006");
    let back = back.ok_or("the row is gone after undo")?;
    same!(d.text(back, 3), before, "undo under another sort");

    // A filter that leaves fewer rows than the active row's place keeps
    // the active cell in the view.
    d.key("secondary-end");
    let kept = d.host("Orders at least 390", |s, cx| {
        s.set_column_filter(&ColumnId::new("orders"), Some(Condition::AtLeast(Value::Int(390))), cx)
    });
    ensure!(kept, "the filter was refused");
    let (active, rows) = (d.active(), d.rows());
    ensure!(active.row < rows, "the active row {} is past the {rows} rows left", active.row);
    d.key("down up");
    ensure!(d.active().row < rows, "moving left the rows");
    d.action(Box::new(grid_gpui::ClearFilters));
    Ok(())
}

/// Edits at the edges: a paste past the last row, a key on a group row,
/// and clearing every cell at once.
pub fn edges(d: &mut Driver) -> Outcome {
    let rows = d.rows();
    d.key("secondary-end left left left");
    let last = d.active();
    same!(last.row, rows - 1, "on the last row");
    d.set_clipboard("1\n2\n3\n");
    d.key("secondary-v");
    let pasted = d.text(rows - 1, last.column);
    same!(pasted, "1", "the first pasted line on the last row");
    ensure!(d.rows() >= rows, "a paste removed rows");
    d.key("secondary-z");

    d.host("group by City", |s, cx| s.group_by(vec![ColumnId::new("city")], cx));
    d.key("secondary-home");
    let group = d.state(|s| s.plain_text(0, 0));
    d.type_text("x");
    d.key("enter");
    same!(d.state(|s| s.plain_text(0, 0)), group, "typing on a group row");
    ensure!(d.state(|s| s.is_group(0)), "the group row is still a group");
    d.key("escape");
    d.host("no grouping", |s, cx| s.group_by(Vec::new(), cx));

    let first = d.text(0, 0);
    d.key("secondary-a delete");
    let cleared = d.text(0, 0).is_empty() && d.text(rows - 1, 5).is_empty();
    let refused = d.text(0, 0) == first;
    ensure!(cleared || refused, "clearing everything left part of it");
    if cleared {
        d.key("secondary-z");
        same!(d.text(0, 0), first, "one undo brings every cell back");
        same!(d.text(rows - 1, 0), "Customer 100000", "the last row back");
    }
    same!(d.rows(), rows, "clearing keeps the rows");
    Ok(())
}
