// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Column groups that open and close: closed, a group shows its
//! summary columns; open, its detail columns. The columns a group hides
//! are taken out of the shown columns and kept, with their widths, to
//! go back next to the group's other columns when it opens again.

use std::collections::{BTreeSet, HashMap, HashSet};

use grid_core::ColumnId;
use grid_interact::{Cell, Selection};
use grid_layout::{GridLayout, Viewport};
use ui::Context;

use crate::ColumnGroup;
use crate::state::GridState;

/// What the grid holds of its groups' opening and closing.
#[derive(Default)]
pub(crate) struct Collapse {
    /// The groups closed, by title.
    closed: BTreeSet<String>,
    /// Columns a group hides, by place in the table, with their widths
    /// in rems.
    held: HashMap<usize, f32>,
    /// The group's first column and where it started, in rems from the
    /// start of the scrolling columns, and the scroll then, for the
    /// next frame to keep that column in place.
    pending: Option<(ColumnId, f32, f64)>,
}

impl ColumnGroup {
    /// Makes the group one that opens and closes: `open_only` columns
    /// show only while it is open, `closed_only` columns, such as a
    /// total, only while it is closed. Every other column it holds
    /// always shows. Both are among [`columns`](Self::columns).
    pub fn collapsible(mut self, open_only: Vec<ColumnId>, closed_only: Vec<ColumnId>) -> Self {
        self.open_only = open_only;
        self.closed_only = closed_only;
        self
    }

    /// Whether the group opens and closes.
    pub fn can_collapse(&self) -> bool {
        !self.open_only.is_empty() || !self.closed_only.is_empty()
    }
}

impl GridState {
    /// The collapsible groups of every level, outermost first.
    fn collapsible(&self) -> impl Iterator<Item = &ColumnGroup> {
        self.column_groups.iter().flatten().filter(|group| group.can_collapse())
    }

    /// Whether the collapsible group with this title is open; `None`
    /// when no group by that title opens and closes.
    pub fn column_group_open(&self, title: &str) -> Option<bool> {
        self.collapsible()
            .any(|group| group.title == title)
            .then(|| !self.collapse.closed.contains(title))
    }

    /// The titles of the groups closed, in order.
    pub fn closed_column_groups(&self) -> Vec<String> {
        self.collapse.closed.iter().cloned().collect()
    }

    /// Opens or closes the collapsible groups with this title. Closing
    /// hides the columns shown only open and shows those shown only
    /// closed; the active cell on a column it hides moves to the
    /// group's first column left, and the group's first column keeps
    /// its place on screen, or comes to the start of the scrolling
    /// columns when they were scrolled past it. Nothing happens for a
    /// title no collapsible group has.
    pub fn set_column_group_open(&mut self, title: &str, open: bool, cx: &mut Context<Self>) {
        if self.column_group_open(title).is_none_or(|now| now == open) {
            return;
        }
        let group = self.collapsible().find(|group| group.title == title).cloned();
        let Some(group) = group else { return };
        let before = self.group_start(&group);
        let active = self.spec(self.selection.active.column).map(|spec| spec.id.clone());
        if open {
            self.collapse.closed.remove(title);
        } else {
            self.collapse.closed.insert(title.to_owned());
        }
        if self.settle_groups() {
            self.columns_changed(cx);
        }
        self.follow_active(&group, active);
        if let (Some((_, from)), Some((id, _))) = (before, self.group_start(&group)) {
            self.collapse.pending = Some((id, from, self.scroll.0));
        }
        let verb = if open { "expanded" } else { "collapsed" };
        self.announce(format!("{title} {verb}"));
        cx.notify();
    }

    /// Opens a closed collapsible group with this title, or closes an
    /// open one.
    pub fn toggle_column_group(&mut self, title: &str, cx: &mut Context<Self>) {
        if let Some(open) = self.column_group_open(title) {
            self.set_column_group_open(title, !open, cx);
        }
    }

    /// The innermost collapsible group holding the active column.
    pub(crate) fn active_column_group(&self) -> Option<String> {
        let id = &self.spec(self.selection.active.column)?.id;
        let levels = self.column_groups.iter().rev();
        let mut groups = levels.flat_map(|level| level.iter());
        let group = groups.find(|group| group.can_collapse() && group.columns.contains(id))?;
        Some(group.title.clone())
    }

    /// Opens or closes the innermost collapsible group holding the
    /// active column, for the keys.
    pub(crate) fn open_active_group(&mut self, open: bool, cx: &mut Context<Self>) {
        if let Some(title) = self.active_column_group() {
            self.set_column_group_open(&title, open, cx);
        }
    }

    /// The group's first shown column and where it starts, in rems from
    /// the start of the scrolling columns.
    fn group_start(&self, group: &ColumnGroup) -> Option<(ColumnId, f32)> {
        let specs = self.table().specs();
        let at = self.columns.iter().position(|index| {
            specs.get(*index).is_some_and(|spec| group.columns.contains(&spec.id))
        })?;
        let lead = self.column_pins.leading.min(at);
        let from = self.widths.get(lead..at).map_or(0.0, |widths| widths.iter().sum());
        Some((specs.get(*self.columns.get(at)?)?.id.clone(), from))
    }

    /// Moves the active cell off a column the group just hid, to the
    /// group's first column left.
    fn follow_active(&mut self, group: &ColumnGroup, active: Option<ColumnId>) {
        let Some(active) = active else { return };
        let specs = self.table().specs();
        let shown = |id: &ColumnId| {
            self.columns.iter().position(|index| specs.get(*index).is_some_and(|s| &s.id == id))
        };
        if !group.columns.contains(&active) || shown(&active).is_some() {
            return;
        }
        let Some(column) = group.columns.iter().find_map(shown) else { return };
        let row = self.selection.active.row;
        self.selection = Selection::at(Cell { row, column });
        self.hold_selection();
        self.follow_edit();
    }

    /// The table's columns the groups hide as they are now open and
    /// closed: a closed group's columns shown only open, an open
    /// group's shown only closed. A closed group left showing nothing,
    /// by itself, with the groups in it or because the user hid its
    /// summary columns, keeps its first column the user did not hide,
    /// so its toggle stays to open it again.
    fn hidden_by_groups(&self) -> HashSet<usize> {
        let table = self.table();
        let index = |id: &ColumnId| table.column_index(id);
        let mut hidden = HashSet::new();
        for group in self.collapsible() {
            let closed = self.collapse.closed.contains(&group.title);
            let hides = if closed { &group.open_only } else { &group.closed_only };
            hidden.extend(hides.iter().filter_map(index));
        }
        // Hidden by the user: not shown, held by a group or folded.
        let by_user = |column: &usize| {
            !self.columns.contains(column)
                && !self.held_by_group(*column)
                && !self.is_folded(*column)
        };
        let mut kept = HashSet::new();
        for group in self.collapsible().filter(|g| self.collapse.closed.contains(&g.title)) {
            let mut columns = group.columns.iter().filter_map(index);
            if columns.clone().all(|column| hidden.contains(&column) || by_user(&column)) {
                kept.extend(columns.find(|column| !by_user(column)));
            }
        }
        hidden.retain(|column| !kept.contains(column));
        hidden
    }

    /// Hides and shows columns as the groups are now open and closed;
    /// says whether any moved. A column shown again goes next to its
    /// group's columns shown, in the group's order, at the width it had.
    pub(crate) fn settle_groups(&mut self) -> bool {
        let hidden = self.hidden_by_groups();
        let back: Vec<usize> =
            self.collapse.held.keys().copied().filter(|column| !hidden.contains(column)).collect();
        let mut changed = false;
        let specs = self.table().specs().to_vec();
        // In each group's order, so neighbours go back in order.
        let mut order: Vec<ColumnId> =
            self.column_groups.iter().flatten().flat_map(|group| group.columns.clone()).collect();
        order.extend(back.iter().filter_map(|index| specs.get(*index).map(|s| s.id.clone())));
        let mut done = HashSet::new();
        for id in order {
            let Some(index) = specs.iter().position(|spec| spec.id == id) else { continue };
            if !back.contains(&index) || !done.insert(index) {
                continue;
            }
            let width = self.collapse.held.remove(&index).unwrap_or(crate::state::COLUMN_REMS);
            let at = self.place_back(&id, &specs);
            self.columns.insert(at, index);
            self.widths.insert(at, width);
            changed = true;
        }
        for at in (0..self.columns.len()).rev() {
            let index = self.columns[at];
            if hidden.contains(&index) && self.columns.len() > 1 {
                self.columns.remove(at);
                let width = self.widths.remove(at);
                self.collapse.held.insert(index, width);
                changed = true;
            }
        }
        changed
    }

    /// Where a column going back goes among the shown: before the next
    /// column of its group that is shown, else after the last before
    /// it, else before the first shown column that follows it in the
    /// table, else at the end.
    fn place_back(&self, id: &ColumnId, specs: &[grid_core::ColumnSpec]) -> usize {
        let shown_at = |other: &ColumnId| {
            self.columns.iter().position(|index| specs.get(*index).is_some_and(|s| &s.id == other))
        };
        let groups = self.column_groups.iter().rev().flatten();
        for group in groups.filter(|group| group.columns.contains(id)) {
            let at = group.columns.iter().position(|other| other == id).unwrap_or(0);
            if let Some(next) = group.columns[at + 1..].iter().find_map(shown_at) {
                return next;
            }
            if let Some(last) = group.columns[..at].iter().rev().find_map(shown_at) {
                return last + 1;
            }
        }
        let index = specs.iter().position(|spec| &spec.id == id).unwrap_or(usize::MAX);
        self.columns.iter().position(|shown| *shown > index).unwrap_or(self.columns.len())
    }

    /// Whether a hidden column is one a group hides, which the list of
    /// hidden columns leaves out.
    pub(crate) fn held_by_group(&self, index: usize) -> bool {
        self.collapse.held.contains_key(&index)
    }

    /// Takes the closed groups from a saved view, after its columns:
    /// a column a group hides that the view does not show is the
    /// group's to show again. Titles no group has are kept and do
    /// nothing.
    pub(crate) fn restore_closed_groups(&mut self, closed: &[String]) {
        self.collapse.closed = closed.iter().cloned().collect();
        self.collapse.held.clear();
        self.collapse.pending = None;
        let hidden = self.hidden_by_groups();
        for index in hidden {
            if !self.columns.contains(&index) {
                self.collapse.held.insert(index, self.start_width(index));
            }
        }
        self.settle_groups();
    }
}

/// Keeps the group just opened or closed in place: its first column
/// where it was, or at the start of the scrolling columns when they
/// were scrolled past it.
pub(crate) fn follow(
    state: &mut GridState,
    layout: &GridLayout,
    viewport: &mut Viewport,
    rem: f32,
) {
    let Some((id, from, scroll)) = state.collapse.pending.take() else { return };
    let specs = state.table().specs();
    let Some(at) =
        state.columns.iter().position(|index| specs.get(*index).is_some_and(|s| s.id == id))
    else {
        return;
    };
    let columns = &layout.columns;
    let lead = layout.column_pins.leading.min(columns.count());
    let start = columns.offset(at.max(lead)) - columns.offset(lead);
    let before = f64::from(from) * f64::from(rem);
    let most = layout.max_scroll(viewport).0;
    let x = if scroll > before { start } else { scroll + (start - before) };
    viewport.scroll_x = x.clamp(0.0, most.max(0.0));
    state.scroll.0 = viewport.scroll_x;
}
