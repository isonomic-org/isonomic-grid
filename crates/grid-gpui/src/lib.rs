// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The grid view.
//!
//! [`GridState`] holds a data source, the view query, the selection
//! and the scroll position. [`GridView`] paints the visible cells in
//! one element: no element per cell, no layout pass per row. A grid
//! of a million rows paints the same few hundred cells as a grid of
//! fifty.

// Derives and attributes from the component library expand to paths
// under this name.
extern crate ui as gpui;

mod actions;
mod builder;
mod builder_view;
mod checkbox;
mod columns;
mod edit;
mod editors;
mod editors_view;
mod element;
mod fill_handle;
mod filter_menu;
mod filter_menu_view;
mod filters;
mod find_bar;
mod held;
mod input;
mod lines;
mod live;
mod menu;
mod paint;
mod painted;
mod pointer;
mod row_actions;
mod rows;
mod scroll;
mod search;
mod state;
mod status_bar;
mod view;

pub use actions::*;
pub use builder::BUILDER_DEPTH;
pub use edit::Editing;
pub use editors::{EditorKind, MOST_LISTED};
pub use filters::StatusLine;
pub use rows::MOST_ROWS;
pub use state::{GridEvent, GridState};
pub use status_bar::StatusText;
pub use view::GridView;

/// Registers the grid's key bindings. Call once at start-up.
pub fn init(cx: &mut ui::App) {
    actions::bind_keys(cx);
}
