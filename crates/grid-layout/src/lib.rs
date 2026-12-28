// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Geometry for a grid: axes of row heights and column widths, pinned
//! regions, scrolling in 64-bit coordinates and hit testing.
//!
//! Nothing here draws. A view asks which rows and columns are visible
//! and where they sit, and paints only those.
//!
//! # Example
//!
//! ```
//! use grid_layout::{Axis, GridLayout, Hit, Pins, Viewport};
//!
//! // Ten million rows of one height cost no memory per row.
//! let layout = GridLayout {
//!     rows: Axis::uniform(10_000_000, 24.0),
//!     columns: Axis::variable(vec![100.0, 80.0, 120.0]),
//!     row_pins: Pins::default(),
//!     column_pins: Pins { leading: 1, trailing: 0 },
//!     header: 30.0,
//! };
//! let view = Viewport { width: 300.0, height: 330.0, scroll_x: 0.0, scroll_y: 120_000_000.0 };
//!
//! // Rows come in three bands: pinned at the top, scrolling, pinned at
//! // the bottom. Offsets are 64-bit, so the far end of the axis is exact.
//! let [_, middle, _] = layout.visible_rows(&view);
//! assert_eq!(middle.indices.start, 5_000_000);
//!
//! // A point in the view falls on a header, a cell or nothing.
//! assert_eq!(layout.hit(&view, 150.0, 10.0), Hit::Header { column: 1 });
//! assert_eq!(layout.hit(&view, 150.0, 30.0 + 24.0 * 2.0 + 1.0), Hit::Cell { row: 5_000_002, column: 1 });
//! ```

#![warn(missing_docs)]

mod axis;
mod grid;
mod merge;
mod resized;
mod responsive;
mod scroll;
mod sizing;
mod wrap;

pub use axis::Axis;
pub use grid::{Band, GridLayout, Hit, Pins, Rect, Viewport};
pub use merge::{MOST_MERGED, MOST_MERGES, Merge, MergeRefusal, Merges};
pub use resized::Resized;
pub use responsive::folded_columns;
pub use scroll::{ScrollAnchor, ScrollScale};
pub use sizing::{Track, fit_widths, flex_widths};
pub use wrap::wrap_starts;
