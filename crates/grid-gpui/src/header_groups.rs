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
pub struct ColumnGroup {
    /// What the span shows.
    pub title: String,
    /// The columns it holds. Shown next to each other, they share one
    /// span; apart, as after a move, each stretch has its own.
    pub columns: Vec<ColumnId>,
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
    /// them away.
    pub fn set_column_groups(&mut self, levels: Vec<Vec<ColumnGroup>>, cx: &mut Context<Self>) {
        self.column_groups = levels;
        cx.notify();
    }

    /// The levels of column groups drawn above the titles.
    pub fn column_groups(&self) -> &[Vec<ColumnGroup>] {
        &self.column_groups
    }

    /// A grid on a pivot: its table titled by the innermost keys, with
    /// the outer keys in levels of column groups above them.
    pub fn from_pivot(pivot: &crate::PivotTable, cx: &mut Context<Self>) -> Self {
        let (table, groups) = pivot.grouped();
        let mut state = Self::new(table, cx);
        state.column_groups = groups;
        state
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
