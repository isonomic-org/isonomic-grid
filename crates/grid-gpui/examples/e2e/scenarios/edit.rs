// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Editing cells, undo and redo, the clipboard, rows and fills.

use grid_interact::Cell;
use ui::Modifiers;

use crate::data::ROWS;
use crate::driver::{Driver, shift};
use crate::{ensure, same};

type Outcome = Result<(), String>;

fn editing(d: &mut Driver) -> Option<(Cell, String, Option<String>)> {
    d.state(|s| s.editing().map(|e| (e.cell, e.line.text().to_owned(), e.error.clone())))
}

pub fn edit(d: &mut Driver) -> Outcome {
    d.click_cell(0, 2, Modifiers::none())?;
    d.type_text("7");
    let open = editing(d).ok_or("typing did not open an editor")?;
    same!((open.0, open.1.as_str()), (Cell { row: 0, column: 2 }, "7"), "the editor");
    d.look("The Orders cell of the first row is open for editing and holds 7.");
    d.key("enter");
    same!(editing(d).map(|e| e.0), None, "Enter closes the editor");
    same!(d.text(0, 2), "7", "the committed value");
    same!(d.active(), Cell { row: 1, column: 2 }, "Enter moves down");

    // F2 opens the cell with its own text; Escape keeps it.
    let before = d.text(1, 2);
    d.key("f2");
    same!(editing(d).map(|e| e.1), Some(before.clone()), "F2 opens with the cell's text");
    d.type_text("9");
    d.key("escape");
    same!(editing(d).map(|e| e.0), None, "Escape closes");
    same!(d.text(1, 2), before, "Escape changes nothing");

    // Text a number column cannot hold is refused and stays open.
    d.click_cell(2, 2, Modifiers::none())?;
    let kept = d.text(2, 2);
    d.type_text("abc");
    d.key("enter");
    let open = editing(d).ok_or("the refused edit closed")?;
    ensure!(open.2.is_some(), "the refused edit gives no reason");
    d.look("The Orders cell of the third row is open with \"abc\", marked as refused.");
    d.key("escape");
    same!(d.text(2, 2), kept, "a refused edit changes nothing");

    // A double click opens the cell with its own text.
    let at = d.cell_point(3, 0)?;
    d.click_at(at, 2, Modifiers::none(), "double click cell 3,0");
    same!(editing(d).map(|e| e.1), Some("Customer 00004".to_owned()), "a double click");
    d.key("escape");

    // Space flips a yes-or-no cell.
    d.click_cell(0, 5, Modifiers::none())?;
    let was = d.text(0, 5);
    d.type_text(" ");
    let flipped = if was == "true" { "false" } else { "true" };
    same!(d.text(0, 5), flipped, "space on Active");
    Ok(())
}

pub fn undo(d: &mut Driver) -> Outcome {
    let original = d.text(0, 2);
    d.click_cell(0, 2, Modifiers::none())?;
    d.type_text("123");
    d.key("enter");
    same!(d.text(0, 2), "123", "the edit");
    d.key("secondary-z");
    same!(d.text(0, 2), original, "undo");
    d.key("secondary-shift-z");
    same!(d.text(0, 2), "123", "redo");
    d.key("secondary-z");

    // Rows: added, deleted and put back where they were.
    d.click_cell(4, 0, Modifiers::none())?;
    d.key("secondary-enter");
    same!(d.rows(), ROWS + 1, "a row added");
    same!(d.text(5, 0), "", "the new row is below, empty");
    same!(d.active().row, 5, "and active");
    d.key("secondary-z");
    same!(d.rows(), ROWS, "undo removes it");
    d.click_cell(5, 1, Modifiers::none())?;
    d.key("secondary-backspace");
    same!(d.rows(), ROWS - 1, "a row deleted");
    same!(d.text(5, 0), "Customer 00007", "the next row moved up");
    d.key("secondary-z");
    same!(d.text(5, 0), "Customer 00006", "undo puts the row back in its place");
    same!(d.rows(), ROWS, "every row back");

    // Fill down copies the top row of the selection.
    d.click_cell(8, 2, Modifiers::none())?;
    d.click_cell(11, 2, shift())?;
    let top = d.text(8, 2);
    let below: Vec<String> = (9..12).map(|r| d.text(r, 2)).collect();
    d.key("secondary-d");
    for row in 9..12 {
        same!(d.text(row, 2), top, "row {row} after fill down");
    }
    d.key("secondary-z");
    let undone: Vec<String> = (9..12).map(|r| d.text(r, 2)).collect();
    same!(undone, below, "one undo puts the fill back");
    ensure!(!d.state(|s| s.can_undo()), "something is left to undo");
    Ok(())
}

pub fn clipboard(d: &mut Driver) -> Outcome {
    d.click_cell(0, 1, Modifiers::none())?;
    d.click_cell(1, 2, shift())?;
    d.key("secondary-c");
    let mut wanted = String::new();
    for row in 0..2 {
        wanted.push_str(&format!("{}\t{}\n", d.text(row, 1), d.text(row, 2)));
    }
    same!(d.clipboard(), Some(wanted.clone()), "copied as tab-separated text");

    d.click_cell(10, 1, Modifiers::none())?;
    d.key("secondary-v");
    for (row, from) in [(10, 0), (11, 1)] {
        same!(
            (d.text(row, 1), d.text(row, 2)),
            (d.text(from, 1), d.text(from, 2)),
            "row {row} after the paste"
        );
    }
    same!(d.text(12, 1).is_empty(), false, "the paste stopped after two rows");

    d.click_cell(13, 1, Modifiers::none())?;
    let city = d.text(13, 1);
    d.key("secondary-x");
    same!(d.clipboard(), Some(format!("{city}\n")), "cut puts the cell on the clipboard");
    same!(d.text(13, 1), "", "and clears it");
    d.key("secondary-z");
    same!(d.text(13, 1), city, "undo puts it back");

    // A paste with a field the column cannot hold changes nothing.
    d.set_clipboard("12\nnot a number\n");
    d.click_cell(6, 2, Modifiers::none())?;
    let kept: Vec<String> = (6..8).map(|r| d.text(r, 2)).collect();
    d.key("secondary-v");
    let after: Vec<String> = (6..8).map(|r| d.text(r, 2)).collect();
    same!(after, kept, "a refused paste");

    // Delete clears the selection.
    d.click_cell(3, 2, Modifiers::none())?;
    d.click_cell(4, 3, shift())?;
    d.key("delete");
    let cleared: Vec<String> = [(3, 2), (3, 3), (4, 2), (4, 3)].map(|(r, c)| d.text(r, c)).into();
    ensure!(cleared.iter().all(String::is_empty), "Delete left {cleared:?}");
    Ok(())
}
