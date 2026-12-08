// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Columns: resizing, moving, pinning, hiding, and the context menu.

use ui::{Modifiers, point, px};

use crate::driver::Driver;
use crate::{ensure, same};

type Outcome = Result<(), String>;

fn shown(d: &mut Driver) -> Vec<String> {
    d.state(|s| s.shown_columns().iter().map(|c| c.as_str().to_owned()).collect())
}

pub fn resize(d: &mut Driver) -> Outcome {
    let before = d.state(|s| s.widths()[0]);
    let edge = d.read(|v, _| v.header_edge(0)).ok_or("the first column's edge is not drawn")?;
    d.drag(edge, edge + point(px(120.), px(0.)), "drag the Customer column's edge 120 px right");
    let wider = d.state(|s| s.widths()[0]);
    ensure!(wider > before, "the column is {wider} wide, was {before}");
    let x = d.read(|v, _| v.cell_bounds(0, 1)).ok_or("the City cell is not drawn")?.origin.x;
    let edge = d.read(|v, _| v.header_edge(0)).ok_or("the edge is gone")?;
    ensure!(
        (x - edge.x).abs() < px(2.),
        "the next column starts at {x:?}, the edge is at {:?}",
        edge.x
    );
    d.look(
        "The Customer column is wide, with space after the names; the City column starts after it.",
    );
    // A double click on the edge fits the column to its text.
    d.click_at(edge, 2, Modifiers::none(), "double click the Customer column's edge");
    let fitted = d.state(|s| s.widths()[0]);
    ensure!(fitted < wider, "fitting left the column at {fitted} (dragged to {wider})");
    // Dragged far left, a column keeps a least width.
    let edge = d.read(|v, _| v.header_edge(0)).ok_or("the edge is gone")?;
    d.drag(edge, point(px(1.), edge.y), "drag the edge to the window's left side");
    let least = d.state(|s| s.widths()[0]);
    ensure!(least > 0., "the column was dragged to {least} wide");
    Ok(())
}

pub fn reorder(d: &mut Driver) -> Outcome {
    let from = d.read(|v, _| v.header_point(0)).ok_or("no header")?;
    let to = d.read(|v, _| v.header_point(2)).ok_or("no header")?;
    d.click_cell(3, 0, Modifiers::none())?;
    d.drag(from, to, "drag the Customer title onto the Orders title");
    same!(
        shown(d),
        ["city", "orders", "customer", "revenue", "since", "active"],
        "the columns' order"
    );
    same!(d.text(3, 2), "Customer 00004", "the column's cells moved with it");
    same!(d.active().column, 2, "the active cell went with its column");
    same!(d.state(|s| s.query().sort.len()), 0, "a drag does not sort");
    let title = d.read(|v, _| v.header_point(0)).ok_or("no header")?;
    d.click_at(title, 1, Modifiers::none(), "click the City title");
    same!(d.state(|s| s.query().sort.len()), 1, "a click still sorts");
    Ok(())
}

pub fn pinning(d: &mut Driver) -> Outcome {
    d.host("make every column 40 rem wide", |s, cx| {
        for column in 0..6 {
            s.set_width(column, 40.0, cx);
        }
    });
    d.click_cell(2, 0, Modifiers::none())?;
    d.action(Box::new(grid_gpui::PinThroughColumn));
    same!(d.state(|s| s.pins().0.leading), 1, "columns pinned through Customer");
    let pinned = d.read(|v, _| v.cell_bounds(2, 0)).ok_or("no cell")?.origin;
    let next = d.read(|v, _| v.cell_bounds(2, 1)).ok_or("no cell")?.origin;
    let strip = d.pixels();
    d.wheel(500., 0.);
    let moved = d.read(|v, _| v.cell_bounds(2, 0)).ok_or("the pinned cell is gone")?.origin;
    same!(moved, pinned, "the pinned column stays");
    let scrolled_x = d.read(|v, _| v.cell_bounds(2, 1)).map(|b| b.origin.x);
    ensure!(scrolled_x != Some(next.x), "the City column did not move");
    if let (Some(before), Some(now)) = (strip, d.pixels()) {
        // The pinned column's pixels, under the header, are unchanged.
        let scale = before.width as f32 / d.size.0;
        let (x, y) = ((f32::from(pinned.x) * scale) as u32, (f32::from(pinned.y) * scale) as u32);
        let w = (200. * scale) as u32;
        let h = (200. * scale) as u32;
        ensure!(
            before.crop(x, y, w, h) == now.crop(x, y, w, h),
            "the pinned column's pixels changed"
        );
        ensure!(before.rgba != now.rgba, "nothing on screen moved");
    }
    d.look(
        "The Customer column stays at the left; the columns to its right are scrolled under it.",
    );
    d.host("pin the first row", |s, cx| s.pin_rows(1, 0, cx));
    let top = d.read(|v, _| v.cell_bounds(0, 0)).ok_or("no first row")?.origin;
    d.wheel(0., 3_000.);
    let still = d.read(|v, _| v.cell_bounds(0, 0)).ok_or("the pinned row is gone")?.origin;
    same!(still, top, "the pinned row stays");
    d.action(Box::new(grid_gpui::UnpinColumns));
    same!(d.state(|s| s.pins().0.leading), 0, "unpinned");
    Ok(())
}

pub fn hide(d: &mut Driver) -> Outcome {
    d.click_cell(0, 1, Modifiers::none())?;
    d.action(Box::new(grid_gpui::HideColumn));
    same!(shown(d), ["customer", "orders", "revenue", "since", "active"], "City hidden");
    let hidden = d.state(|s| s.hidden_columns());
    same!(hidden.len(), 1, "hidden columns");
    d.action(Box::new(grid_gpui::ShowAllColumns));
    same!(shown(d).len(), 6, "every column shown again");
    same!(d.text(0, 1).is_empty(), false, "the City column has its cells");
    Ok(())
}

pub fn menu(d: &mut Driver) -> Outcome {
    let title = d.read(|v, _| v.header_point(2)).ok_or("no header")?;
    d.right_click(title, "secondary click the Orders title");
    d.look(
        "A menu is open at the Orders title with sorting, filtering, pinning, fitting and hiding.",
    );
    d.key("escape");
    d.action(Box::new(grid_gpui::SortDescending));
    same!(d.state(|s| s.sorted(2)), Some(grid_core::Direction::Descending), "the menu's column");
    d.action(Box::new(grid_gpui::ClearSort));
    same!(d.state(|s| s.sorted(2)), None, "sort cleared");
    let cell = d.cell_point(5, 3)?;
    d.right_click(cell, "secondary click cell 5,3");
    same!(d.active(), grid_interact::Cell { row: 5, column: 3 }, "the cell becomes the selection");
    d.look(
        "A menu is open at a Revenue cell, wholly inside the window; where the window is \
         shorter than the menu, it scrolls to cut, copy, paste, rows and fill down.",
    );
    d.key("escape");
    Ok(())
}
