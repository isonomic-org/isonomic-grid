// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What assistive technology hears of the active cell.

use crate::state::GridState;

/// How the focused grid names its active cell, for assistive
/// technology that reads the focused node's value: the column's
/// title, the text, and the row.
pub(crate) fn active_text(state: &mut GridState) -> String {
    let active = state.selection.active;
    if state.row_count() == 0 {
        return "No rows".to_owned();
    }
    if state.group_open(active.row).is_some() {
        return state.cell_text(active.row, 0);
    }
    let title = state.spec(active.column).map(|spec| spec.title.clone()).unwrap_or_default();
    let write = state.shown_writer(active.column);
    let text = state.text_as(active.row, active.column, &write);
    let details = match (active.column, state.detail_open(active.row)) {
        (0, Some(true)) => ", details open",
        (0, Some(false)) => ", details closed",
        _ => "",
    };
    let rows = state.rows_selected_text().map_or_else(String::new, |rows| format!(", {rows}"));
    format!("{title}: {text}, row {}{details}{rows}", active.row.saturating_add(1))
}
