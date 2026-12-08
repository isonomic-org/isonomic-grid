// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Interaction state for a grid, with no drawing: the active cell and
//! selected ranges, keyboard navigation, row selection that scales to
//! windowed sources, an edit log for undo and redo, and the line of text
//! being edited in a cell, and the marks cells show for changes and
//! for edits a source has not taken yet.

mod line;
mod log;
mod marks;
mod rows;
mod selection;
mod series;

pub use line::LineEdit;
pub use log::EditLog;
pub use marks::{CellMarks, FLASH_MS, Mark, Ticket};
pub use rows::RowSelection;
pub use selection::{Cell, CellRange, Move, Selection};
pub use series::continue_series;
