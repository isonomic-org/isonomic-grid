// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Groups of columns drawn above their titles: levels of the header,
//! each a row of spans over the columns each group holds, as a pivot's
//! keys across the top.

use grid_core::ColumnId;
use ui::Context;

use crate::state::GridState;

/// A group of columns in a level of the header: its title over the
/// columns it holds, by ID.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct ColumnGroup {
    /// What the span shows.
    pub title: String,
    /// The columns it holds. Shown next to each other, they share one
    /// span; apart, as after a move, each stretch has its own.
    pub columns: Vec<ColumnId>,
    /// Columns shown only while the group is open, when it opens and
    /// closes; see [`collapsible`](Self::collapsible).
    pub open_only: Vec<ColumnId>,
    /// Columns shown only while the group is closed, such as a total.
    pub closed_only: Vec<ColumnId>,
}

impl ColumnGroup {
    /// A group titled `title` over the columns with these IDs.
    pub fn new(title: &str, columns: Vec<ColumnId>) -> Self {
        Self { title: title.to_owned(), columns, open_only: Vec::new(), closed_only: Vec::new() }
    }
}

/// One span drawn: its title and where it runs.
pub(crate) struct Run {
    pub(crate) title: String,
    pub(crate) x: f32,
    pub(crate) width: f32,
}

impl GridState {
    /// Draws levels of column groups above the titles, the outermost
    /// first: the header is a row taller per level. A column held by
    /// no group of a level has an empty span there. `Vec::new()` takes
    /// them away. Collapsible groups hide and show their columns as
    /// they are open or closed.
    pub fn set_column_groups(&mut self, levels: Vec<Vec<ColumnGroup>>, cx: &mut Context<Self>) {
        self.column_groups = levels;
        if self.settle_groups() {
            self.columns_changed(cx);
        }
        cx.notify();
    }

    /// The levels of column groups drawn above the titles.
    pub fn column_groups(&self) -> &[Vec<ColumnGroup>] {
        &self.column_groups
    }

    /// How many rows of groups the header has above its titles.
    pub(crate) fn header_levels(&self) -> usize {
        self.column_groups.len()
    }

    /// The group of a level that holds a shown column, by its place.
    fn group_of(&self, level: usize, column: usize) -> Option<usize> {
        let id = &self.spec(column)?.id;
        let groups = self.column_groups.get(level)?;
        groups.iter().position(|group| group.columns.contains(id))
    }
}

/// The spans of every level over the columns in view that are pinned
/// or not, as `pinned` says: one per stretch of neighbouring columns a
/// group holds, by level.
pub(crate) fn runs(
    state: &GridState,
    columns: &[(usize, f32, f32, bool)],
    pinned: bool,
) -> Vec<(usize, Run)> {
    let mut out = Vec::new();
    for level in 0..state.header_levels() {
        let mut open: Option<(usize, Run)> = None;
        for (column, x, width, is_pinned) in columns {
            let group = (*is_pinned == pinned).then(|| state.group_of(level, *column)).flatten();
            match (&mut open, group) {
                (Some((at, run)), Some(group))
                    if *at == group && (run.x + run.width - x).abs() < 0.5 =>
                {
                    run.width += width;
                }
                _ => {
                    out.extend(open.take().map(|(_, run)| (level, run)));
                    if let Some(group) = group {
                        let title = state.column_groups[level][group].title.clone();
                        open = Some((group, Run { title, x: *x, width: *width }));
                    }
                }
            }
        }
        out.extend(open.map(|(_, run)| (level, run)));
    }
    out
}

/// Lays out the titles, those of scrolling columns first and pinned ones
/// over them, and the groups of columns above them, one run per stretch
/// of columns a group holds in view; gives the runs' levels, titles and
/// bounds.
#[allow(clippy::type_complexity)]
pub(crate) fn titles(
    state: &mut GridState,
    (columns, cells): (&[(usize, f32, f32, bool)], &mut Vec<crate::painted::Painted>),
    (titles, row_height, tint): (f32, f32, crate::painted::Tint),
    (at, clip): (
        &dyn Fn(f32, f32, f32, f32) -> ui::Bounds<ui::Pixels>,
        &dyn Fn(bool, bool) -> ui::Bounds<ui::Pixels>,
    ),
) -> Vec<(usize, String, ui::Bounds<ui::Pixels>)> {
    use crate::painted::Painted;
    let mut spans = Vec::new();
    for pinned in [false, true] {
        for (column, x, width, _) in columns.iter().filter(|slot| slot.3 == pinned) {
            let tint = match tint.header {
                Some(held) if held == *column => 1 + u8::from(tint.pressed),
                _ => 0,
            };
            let (text, right) = (state.header_title(*column), state.is_numeric(*column));
            let bounds = at(*x, titles, *width, row_height);
            let mut title = Painted::header(bounds, text, right, pinned, clip(pinned, true), tint);
            title.sort = state.sort_mark(*column).map(|mark| (*column, mark));
            cells.push(title);
        }
        for (level, run) in runs(state, columns, pinned) {
            let bounds = at(run.x, level as f32 * row_height, run.width, row_height);
            spans.push((level, run.title.clone(), bounds));
            let within = clip(pinned, true);
            cells.push(Painted::header(bounds, run.title, false, pinned, within, 0));
        }
    }
    spans
}
