// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

/// What a [`GridState`](crate::GridState) tells its observers. More events may come in
/// later versions, so a host's match ends with a wildcard.
///
/// ```compile_fail,E0004
/// fn name(event: &grid_gpui::GridEvent) -> &'static str {
///     use grid_gpui::GridEvent::*;
///     match event {
///         Changed => "changed",
///         SelectionChanged => "selection",
///         ColumnsChanged => "columns",
///         Refused(_) => "refused",
///         Notice(_) => "notice",
///     }
/// }
/// ```
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum GridEvent {
    /// The rows shown changed: an edit, or a new query.
    Changed,
    /// The active cell or the selected ranges changed.
    SelectionChanged,
    /// Columns were moved, hidden, shown, resized or pinned, or a saved
    /// view was restored: what [`GridState::view_state`](crate::GridState::view_state) saves outside
    /// the query changed.
    ColumnsChanged,
    /// A paste, an edit or a query was refused, and why. Nothing was
    /// changed.
    Refused(String),
    /// Something the user should know about an action that went
    /// ahead, such as rows left out of a copy at the limit.
    Notice(String),
    /// A figure of a pivot was activated (Enter, F2 or a double click
    /// on it): its row group's and column's keys and the flat query
    /// whose rows make it, for the host to show.
    DrillThrough(Box<crate::DrillThrough>),
    /// Work on the rows of a big table started, finished or was
    /// cancelled in the background ([`GridState::is_computing`](crate::GridState::is_computing)).
    Computing(crate::Computing),
    /// The user asked to open a link cell's link, by a press with the
    /// platform's command key or the open-link key: what to open, an
    /// `http`, `https` or `mailto` link. The host opens it, or not;
    /// the grid does nothing more.
    OpenLink(String),
}
