// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The grid view.
//!
//! [`GridState`] holds a data source, the view query, the selection
//! and the scroll position. [`GridView`] paints the visible cells in
//! one element: no element per cell, no layout pass per row. A grid
//! of a million rows paints the same few hundred cells as a grid of
//! fifty.
//!
//! # Using it
//!
//! Call [`init`] once at start-up to bind the grid's keys. Make a
//! [`GridState`] entity over a [`grid_core::Table`] and a [`GridView`]
//! over it, and put the view where the grid should be. The host talks
//! to the state: it sets the query, sorts, filters, selects and edits
//! through it, listens for [`GridEvent`]s, and takes what the user
//! changed with [`GridState::take_changes`] to save it.
//!
//! ```no_run
//! extern crate ui as gpui;
//!
//! use grid_core::{ColumnSpec, ColumnType, Table, Value};
//! use grid_gpui::{GridEvent, GridState, GridView};
//! use ui::{AppContext as _, Focusable as _, WindowOptions};
//!
//! fn main() {
//!     ui::application().run(|cx| {
//!         ui::init(cx);
//!         grid_gpui::init(cx);
//!         let mut table = Table::new(vec![
//!             ColumnSpec::new("name", "Name", ColumnType::Text),
//!             ColumnSpec::new("score", "Score", ColumnType::Int),
//!         ]);
//!         let _ = table.push(&[Value::text("Ada"), Value::Int(9)]);
//!         let _ = ui::open_window(WindowOptions::default(), cx, |window, cx| {
//!             let state = cx.new(|cx| GridState::new(table, cx));
//!             cx.subscribe(&state, |state, event: &GridEvent, cx| {
//!                 if *event == GridEvent::Changed {
//!                     let changes = state.update(cx, |state, _| state.take_changes());
//!                     // Write `changes` to the app's own store here.
//!                     let _ = changes;
//!                 }
//!             })
//!             .detach();
//!             let grid = cx.new(|cx| GridView::new(state, cx));
//!             let focus = grid.read(cx).focus_handle(cx);
//!             window.focus(&focus, cx);
//!             grid
//!         });
//!     });
//! }
//! ```
//!
//! When the rows live in a database or behind a service, make the
//! state with [`GridState::paged`] over a [`grid_core::PagedSource`]
//! and call [`GridState::poll_source`] when the source has answers:
//! the grid fetches the rows it shows and draws placeholders
//! meanwhile.
//!
//! `INTEGRATION.md` at the top of the repository walks through the
//! same steps, and `examples/demo.rs` runs them without a window.

#![warn(missing_docs)]

// Derives and attributes from the component library expand to paths
// under this name.
extern crate ui as gpui;

mod a11y;
mod a11y_active;
mod actions;
mod anchor;
mod background;
mod border_rules;
mod bound;
mod builder;
mod builder_focus;
mod builder_named;
mod builder_text;
mod builder_view;
mod by_type;
mod cell_painter;
mod checkbox;
mod choice_ops;
mod clipboard;
mod column_dialogs;
mod columns;
mod declared;
mod density;
mod detail;
mod detail_arrow;
mod drag_held;
mod drawn;
mod edit;
mod editors;
mod editors_view;
mod element;
mod element_paint;
mod empty_state;
mod event;
mod fill_handle;
mod filter_menu;
mod filter_menu_read;
mod filter_menu_view;
mod filter_panel;
mod filter_row;
mod filter_row_ops;
mod filter_row_view;
mod filter_sections;
mod filter_undo;
mod filters;
mod find_bar;
mod frame;
mod from_rows;
mod grid_lines;
mod group_checks;
mod group_collapse;
mod group_toggle;
mod groups;
mod gutter;
mod header_groups;
mod header_tip;
mod held;
mod hidden_rows;
mod images;
mod import_preview;
mod input;
mod key_actions;
mod lines;
mod link;
mod link_parts;
mod live;
mod live_cells;
mod live_order;
mod live_queue;
mod load_banner;
mod menu;
mod menu_named;
mod menu_text;
mod merge;
mod new_row;
mod paged;
mod paged_asks;
mod paged_find;
mod paged_group_checks;
mod paged_held;
mod paged_undo;
mod pagination;
mod paint;
mod painted;
mod painter_parts;
mod painters;
mod pivot_ask;
mod pivot_rows;
mod pivot_table;
mod placement;
mod pointer;
mod progress;
mod rating_parts;
mod relations;
mod rename;
mod responsive;
mod retype_dialog;
mod rich_art;
mod row_actions;
mod row_checks;
mod row_delete;
mod row_delete_dialog;
mod row_drag;
mod row_heights;
mod row_numbers;
mod row_resize;
mod rows;
mod saving;
mod schema_ops;
mod scroll;
mod search;
mod sizing;
mod sort_marks;
mod sort_rules;
mod sorting;
mod state;
mod state_changes;
mod status_bar;
mod style_paint;
mod style_rules;
mod theme;
mod tool_panel;
mod tool_panel_view;
mod touch;
mod tree_view;
mod types;
mod view;
mod view_actions;
mod view_state;
mod wrap;
mod wrap_paint;

/// What a derived cell shows when it could not be derived: its
/// derivation is not registered, failed, or gave a value of another
/// type ([`grid_core::Table::derive_failed`]).
pub const DERIVE_ERROR_TEXT: &str = "#ERROR";

pub use a11y::{AccessibleNode, AccessibleRole};
pub use actions::*;
pub use background::{BACKGROUND_ROWS, Computing};
pub use border_rules::BorderRule;
pub use builder::BUILDER_DEPTH;
pub use builder_text::TextTest;
pub use cell_painter::{CellPainter, PainterColors};
pub use clipboard::Copied;
pub use declared::DeclaredWidget;
pub use edit::Editing;
pub use editors::{EditorKind, MOST_LISTED};
pub use empty_state::Empty;
pub use event::GridEvent;
pub use filter_panel::PanelFilter;
pub use filter_row::MOST_FILTER_CHARS;
pub use filters::{ColumnSections, StatusLine};
pub use grid_interact::Ticket;
pub use grid_layout::{MOST_MERGED, MOST_MERGES, MergeRefusal};
pub use grid_lines::{CellBorders, GridLines};
pub use header_groups::ColumnGroup;
pub use header_tip::CellTip;
pub use images::{IMAGE_CACHE_BYTES, ImageLoader, ImageState};
pub use import_preview::{
    IMPORT_TYPES, ImportEvent, ImportPreviewView, PREVIEW_ROWS, import_type_label,
};
pub use link::LINK_TYPE;
pub use live_cells::{LiveCell, LiveWhen, LiveWidget, MOST_LIVE_ELEMENTS, MOST_LIVE_VIEWS};
pub use live_queue::MOST_QUEUED;
pub use load_banner::SHOWN_REASON_CHARS;
pub use merge::CellSpan;
pub use paged_asks::Lookup;
pub use painter_parts::ART_FIT_REMS;
pub use painters::{MOST_SPARK_POINTS, Painter};
pub use pivot_rows::DrillThrough;
pub use pivot_table::{PIVOT_PARENT, PIVOT_TOTALS, PivotTable, every_row};
pub use progress::PROGRESS_DELAY;
pub use relations::{MISSING_ROW, MOST_NAMED};
pub use responsive::FOLD_SLACK_REMS;
pub use row_checks::CheckState;
pub use row_heights::MOST_ROW_REMS;
pub use rows::MOST_ROWS;
pub use saving::Outgoing;
pub use state::GridState;
pub use status_bar::StatusText;
pub use style_rules::MOST_STYLE_RULES;
pub use theme::GridTheme;
pub use tool_panel::{PanelColumn, PanelTab, PinSide};
pub use view::GridView;
pub use wrap::MOST_MEASURED_A_FRAME;

/// Registers the grid's key bindings. Call once at start-up.
pub fn init(cx: &mut ui::App) {
    actions::bind_keys(cx);
}
