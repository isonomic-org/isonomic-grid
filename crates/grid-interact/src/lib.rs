// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Interaction state for a grid, with no drawing: the active cell and
//! selected ranges, keyboard navigation, row selection that scales to
//! windowed sources, an edit log for undo and redo, and the line of text
//! being edited in a cell, and the marks cells show for changes and
//! for edits a source has not taken yet.
//!
//! Positions here are view positions: a [`Cell`]'s row is its place in
//! the flattened result. A host that keeps a selection across a sort
//! or a filter holds the rows by ID ([`RowSelection`], or the view
//! row's `RowId`) and maps them back.
//!
//! # Example
//!
//! ```
//! use grid_core::*;
//! use grid_interact::{Cell, EditLog, Move, Selection, continue_series};
//! use grid_query::MemorySource;
//!
//! // Keyboard movement and ranges over a view of 100 rows and 4 columns.
//! let mut selection = Selection::at(Cell { row: 0, column: 0 });
//! selection.navigate(Move::Down, 100, 4, 20, false);
//! selection.navigate(Move::Right, 100, 4, 20, true);
//! assert_eq!(selection.active, Cell { row: 1, column: 0 });
//! assert_eq!(selection.ranges[0].cell_count(), 2);
//!
//! // Undo and redo through any source that takes edits.
//! let mut table = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
//! let row = table.push(&[Value::Int(1)])?;
//! let mut source = MemorySource::new(table);
//! let mut log = EditLog::new(100);
//! let set = Edit::SetCell { row, column: ColumnId::new("n"), value: Value::Int(2) };
//! log.apply(&mut source, &[set])?;
//! log.undo(&mut source)?;
//! assert_eq!(source.table().get(0, 0), Value::Int(1));
//! log.redo(&mut source)?;
//! assert_eq!(source.table().get(0, 0), Value::Int(2));
//!
//! // A fill goes on with a series.
//! assert_eq!(
//!     continue_series(&[Value::Int(2), Value::Int(4)], 2),
//!     vec![Value::Int(6), Value::Int(8)],
//! );
//! # Ok::<(), SourceError>(())
//! ```

#![warn(missing_docs)]

mod coalesce;
mod line;
mod log;
mod marks;
mod rows;
mod selection;
mod series;

pub use coalesce::coalesce_edits;
pub use line::LineEdit;
pub use log::EditLog;
pub use marks::{CellMarks, FLASH_MS, Mark, Ticket};
pub use rows::RowSelection;
pub use selection::{Cell, CellRange, Move, Selection};
pub use series::continue_series;
