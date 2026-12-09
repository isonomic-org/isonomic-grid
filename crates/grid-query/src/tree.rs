// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Rows shown as a tree, by a column holding each row's parent.

use grid_core::{ColumnType, OpenGroups, RowId, SourceError, Table, Value};

use crate::exec::ViewRow;

/// A row of a tree that has rows under it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct TreeNode {
    /// How many rows are directly under it.
    pub children: usize,
    /// Whether they follow it.
    pub open: bool,
}

impl TreeNode {
    /// A row with `children` rows directly under it, shown when `open`.
    pub fn new(children: usize, open: bool) -> Self {
        Self { children, open }
    }
}

/// The rows in tree order, and for each the node it is when it has
/// rows under it.
pub(crate) struct Laid {
    pub rows: Vec<ViewRow>,
    pub nodes: Vec<Option<TreeNode>>,
}

/// The column of parents, checked: there and holding references.
pub(crate) fn parent_column(table: &Table, id: &grid_core::ColumnId) -> Result<usize, SourceError> {
    let index = table.column_index(id).ok_or(SourceError::UnknownColumn)?;
    match table.specs().get(index).map(|spec| spec.ty) {
        Some(ColumnType::Ref) => Ok(index),
        _ => Err(SourceError::WrongType(id.clone())),
    }
}

/// The rows a tree shows: those kept, and every ancestor of one, in
/// table order.
pub(crate) fn with_ancestors(table: &Table, parent: usize, kept: &[u32]) -> Vec<u32> {
    let mut shown = vec![false; table.len()];
    for row in kept {
        let mut at = *row as usize;
        // At most as many steps as rows: a loop of parents ends there.
        for _ in 0..=table.len() {
            if std::mem::replace(&mut shown[at], true) {
                break;
            }
            match parent_of(table, parent, at) {
                Some(up) => at = up,
                None => break,
            }
        }
    }
    (0..table.len() as u32).filter(|row| shown[*row as usize]).collect()
}

fn parent_of(table: &Table, parent: usize, row: usize) -> Option<usize> {
    match table.get(row, parent) {
        Value::Ref(id) => table.row_of(RowId(id)).filter(|up| *up != row),
        _ => None,
    }
}

/// Lays out the rows shown, already in the query's order, as a tree:
/// each row's children follow it in that order while it is open.
pub(crate) fn lay_out(table: &Table, parent: usize, sorted: &[u32], open: &OpenGroups) -> Laid {
    // Each row's place in the sorted list, by table position.
    let mut place = vec![usize::MAX; table.len()];
    for (at, row) in sorted.iter().enumerate() {
        place[*row as usize] = at;
    }
    let up: Vec<Option<usize>> = sorted
        .iter()
        .map(|row| parent_of(table, parent, *row as usize).map(|up| place[up]))
        .map(|up| up.filter(|at| *at != usize::MAX))
        .collect();
    // A row under itself through its ancestors is a root: walk each
    // chain once, marking rows seen on the walk and those settled.
    let mut parent_at: Vec<Option<usize>> = up.clone();
    let mut state = vec![0u8; sorted.len()];
    for start in 0..sorted.len() {
        let mut chain = Vec::new();
        let mut at = Some(start);
        while let Some(node) = at {
            match state[node] {
                2 => break,
                1 => {
                    // A loop: the row that closes it becomes a root.
                    if let Some(last) = chain.last() {
                        parent_at[*last] = None;
                    }
                    break;
                }
                _ => {
                    state[node] = 1;
                    chain.push(node);
                    at = parent_at[node];
                }
            }
        }
        for node in chain {
            state[node] = 2;
        }
    }
    let mut children: Vec<Vec<usize>> = vec![Vec::new(); sorted.len()];
    let mut roots = Vec::new();
    for (at, up) in parent_at.iter().enumerate() {
        match up {
            Some(up) => children[*up].push(at),
            None => roots.push(at),
        }
    }
    let mut rows = Vec::with_capacity(sorted.len());
    let mut nodes = Vec::with_capacity(sorted.len());
    // Depth first, with a stack of its own: a deep tree is no deeper a
    // call stack.
    let mut stack: Vec<(usize, usize)> = roots.iter().rev().map(|at| (*at, 0)).collect();
    while let Some((at, depth)) = stack.pop() {
        let row = sorted[at];
        let id = table.row_id(row as usize).unwrap_or(RowId(0));
        rows.push(ViewRow::Data { depth, row, id });
        let under = &children[at];
        if under.is_empty() {
            nodes.push(None);
            continue;
        }
        let is_open = open.is_open(&[Value::Ref(id.0)]);
        nodes.push(Some(TreeNode { children: under.len(), open: is_open }));
        if is_open {
            stack.extend(under.iter().rev().map(|child| (*child, depth + 1)));
        }
    }
    Laid { rows, nodes }
}
