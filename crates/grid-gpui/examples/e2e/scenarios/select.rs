// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Selecting with the pointer and the keys, ranges, and moving about.

use grid_interact::Cell;
use ui::{Modifiers, point, px};

use crate::data::ROWS;
use crate::driver::{Driver, HEIGHT, secondary, shift};
use crate::{ensure, same};

type Outcome = Result<(), String>;

fn at(row: usize, column: usize) -> Cell {
    Cell { row, column }
}

/// The selection's ranges as first and last rows and columns.
fn ranges(d: &mut Driver) -> Vec<((usize, usize), (usize, usize))> {
    d.selection().ranges.iter().map(|r| (r.rows(), r.columns())).collect()
}

pub fn select(d: &mut Driver) -> Outcome {
    d.click_cell(1, 0, Modifiers::none())?;
    same!(d.active(), at(1, 0), "a click");
    same!(ranges(d), [((1, 1), (0, 0))], "one cell");
    d.click_cell(4, 2, shift())?;
    same!(ranges(d), [((1, 4), (0, 2))], "a shift click extends");
    same!(d.state(|s| s.status().selection.cells), 12, "cells the status bar counts");
    d.click_cell(8, 3, secondary())?;
    same!(d.active(), at(8, 3), "a command click moves the active cell");
    same!(ranges(d), [((1, 4), (0, 2)), ((8, 8), (3, 3))], "and adds a range");
    d.look("Two selected areas: Customer to Orders over rows 2 to 5, and one Revenue cell lower down, outlined.");
    d.key("secondary-a");
    same!(ranges(d), [((0, ROWS - 1), (0, 5))], "everything");
    d.click_cell(2, 1, Modifiers::none())?;
    d.key("shift-space");
    same!(ranges(d), [((2, 2), (0, 5))], "the active cell's row");
    d.key("ctrl-space");
    same!(ranges(d), [((0, ROWS - 1), (1, 1))], "the active cell's column");
    Ok(())
}

pub fn range_drag(d: &mut Driver) -> Outcome {
    let from = d.cell_point(2, 0)?;
    let to = d.cell_point(6, 2)?;
    d.drag(from, to, "drag from cell 2,0 to cell 6,2");
    same!(ranges(d), [((2, 6), (0, 2))], "the dragged range");
    same!(d.active(), at(2, 0), "the active cell stays where the drag began");

    // Held below the cells, the drag scrolls down and goes on growing.
    let from = d.cell_point(3, 1)?;
    let below = point(from.x, px(HEIGHT - 2.));
    d.press_and_hold(from, below, "press on cell 3,1 and hold below the cells");
    let first = d.read(|v, _| v.visible_rows()).start;
    for _ in 0..10 {
        d.wait(100);
    }
    let later = d.read(|v, _| v.visible_rows()).start;
    d.release(below);
    ensure!(later > first, "holding below the cells did not scroll ({first} then {later})");
    let (rows, _) = ranges(d).last().copied().ok_or("no range")?;
    ensure!(rows.1 > 20, "the range stopped at row {} while the view scrolled", rows.1);
    same!(rows.0, 3, "the range still starts where the drag began");
    Ok(())
}

pub fn keyboard(d: &mut Driver) -> Outcome {
    d.click_cell(0, 0, Modifiers::none())?;
    d.key("down down right");
    same!(d.active(), at(2, 1), "two down, one right");
    d.key("tab");
    same!(d.active(), at(2, 2), "tab");
    d.key("end");
    same!(d.active(), at(2, 5), "end");
    d.key("tab");
    same!(d.active(), at(3, 0), "tab wraps to the next row");
    d.key("shift-tab");
    same!(d.active(), at(2, 5), "shift tab wraps back");
    d.key("home");
    same!(d.active(), at(2, 0), "home");
    d.key("shift-down shift-down shift-right");
    same!(ranges(d), [((2, 4), (0, 1))], "shift with arrows extends");
    same!(d.active(), at(2, 0), "extending keeps the active cell");
    d.key("pagedown");
    let paged = d.active().row;
    ensure!(paged > 10, "page down went to row {paged}");
    let shown = d.read(|v, _| v.visible_rows());
    ensure!(shown.contains(&paged), "the active row {paged} is not in view: {shown:?}");
    d.key("pageup");
    ensure!(d.active().row < paged, "page up did not move up");
    d.key("secondary-down");
    same!(d.active(), at(ROWS - 1, 0), "command down: the last row");
    d.key("secondary-up");
    same!(d.active(), at(0, 0), "command up: the first row");
    d.key("secondary-end");
    same!(d.active(), at(ROWS - 1, 5), "command end: the last cell");
    d.key("secondary-home");
    same!(d.active(), at(0, 0), "command home: the first cell");
    d.key("up left");
    same!(d.active(), at(0, 0), "nothing beyond the first cell");
    d.look("The first cell, Customer 00001, is outlined as the active cell.");
    Ok(())
}
