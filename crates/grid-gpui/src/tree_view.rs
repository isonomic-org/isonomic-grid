// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rows shown as a tree: each row under its parent, indented, with an
//! arrow on a row that has rows under it, opened and closed by its ID.

use grid_core::{ColumnId, TreeSpec, Value, ViewQuery};
use grid_query::{TreeNode, ViewRow};
use ui::{App, Context, Pixels, Point, Window};

use crate::element::PADDING_REMS;
use crate::state::GridState;
use crate::view::GridView;

/// How far each level of a tree is indented, in rems: two spaces.
const TREE_INDENT_REMS: f32 = 0.5;
/// How wide a tree row's arrow is taken to be, in rems, with room to
/// spare for a press.
const TREE_ARROW_REMS: f32 = 1.25;

impl GridState {
    /// Shows the rows as a tree under the rows a column of references
    /// names, or flat again with `None`. A tree cannot be grouped: the
    /// grouping is dropped. Refused with [`GridEvent::Refused`](crate::GridEvent)
    /// for a column that is not there or holds no references.
    pub fn set_tree(&mut self, parent: Option<ColumnId>, cx: &mut Context<Self>) {
        let tree = parent.map(|parent| TreeSpec { parent });
        let group_by = if tree.is_some() { Vec::new() } else { self.query.group_by.clone() };
        let query = ViewQuery { tree, group_by, ..self.query.clone() };
        self.set_query(query, cx);
    }

    /// The tree node a view row is: `None` for a row with nothing under
    /// it, a group row, or a view that is not a tree.
    pub fn tree_node(&mut self, row: usize) -> Option<TreeNode> {
        if self.query.tree.is_none() || self.paged.is_some() {
            return None;
        }
        *self.result().tree.get(row)?
    }

    /// What a tree row's first cell shows before its text: its depth's
    /// indent and an arrow when rows are under it.
    pub(crate) fn tree_prefix(&mut self, row: usize) -> Option<String> {
        if self.query.tree.is_none() || self.paged.is_some() {
            return None;
        }
        let depth = match self.result().rows.get(row)? {
            ViewRow::Data { depth, .. } => *depth,
            ViewRow::Group { .. } => return None,
        };
        // A pivot's rows of the last field never have an arrow, so no
        // room is kept for one.
        let leaf = self.pivot.as_ref().is_some_and(|pivot| depth + 1 >= pivot.fields);
        let arrow = match self.tree_node(row) {
            Some(TreeNode { open: true, .. }) => "▾ ",
            Some(TreeNode { open: false, .. }) => "▸ ",
            None if leaf => "",
            None => "   ",
        };
        // A pivot's levels are its columns of keys: no indent.
        let indent = if self.pivot.is_some() { 0 } else { depth };
        Some(format!("{}{arrow}", "  ".repeat(indent)))
    }

    /// The path a tree row opens and closes by, and whether it is open.
    pub(crate) fn tree_path(&mut self, row: usize) -> Option<(Vec<Value>, bool)> {
        let node = self.tree_node(row)?;
        let id = self.row_id(row)?;
        Some((vec![Value::Ref(id.0)], node.open))
    }

    /// Opens or closes the group or tree row at a view row; a row
    /// already so is left.
    pub fn set_row_open(&mut self, row: usize, open: bool, cx: &mut Context<Self>) {
        let is_open = match self.tree_path(row) {
            Some((_, is_open)) => Some(is_open),
            None => self.group_open(row),
        };
        if is_open.is_some_and(|is_open| is_open != open) {
            self.toggle_group(row, cx);
        }
    }
}

impl GridView {
    /// Whether a press at a point falls on a tree row's arrow, in the
    /// cell it is drawn in (the first, or a pivot row's key), before
    /// its text.
    pub(crate) fn on_tree_arrow(
        &self,
        row: usize,
        column: usize,
        at: Point<Pixels>,
        window: &Window,
        cx: &mut App,
    ) -> bool {
        let depth = self.state.update(cx, |state, _| {
            state.tree_node(row)?;
            if state.tree_column(row) != Some(column) {
                return None;
            }
            match state.result().rows.get(row)? {
                ViewRow::Data { .. } if state.pivot.is_some() => Some(0),
                ViewRow::Data { depth, .. } => Some(*depth),
                ViewRow::Group { .. } => None,
            }
        });
        let (Some(depth), Some(cell)) = (depth, self.cell_bounds(row, column)) else {
            return false;
        };
        let rem = f32::from(window.rem_size());
        let reach = rem * (PADDING_REMS + TREE_INDENT_REMS * depth as f32 + TREE_ARROW_REMS);
        f32::from(at.x - cell.origin.x) < reach
    }
}
