// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Folding a burst of edits from elsewhere into one batch.

use std::collections::HashSet;

use grid_core::{ColumnId, Edit, RowId};

/// The edits with every cell set more than once kept to its last
/// value: a cell edit is dropped when a later edit in the list sets
/// the same cell. Every other edit stays, in order. Applying the result
/// leaves the table as applying the whole list would, when every edit
/// in it applies; it costs one pass and one entry per cell set.
pub fn coalesce_edits(edits: &[Edit]) -> Vec<Edit> {
    let mut seen: HashSet<(RowId, &ColumnId)> = HashSet::new();
    let mut kept: Vec<&Edit> = Vec::with_capacity(edits.len());
    for edit in edits.iter().rev() {
        if let Edit::SetCell { row, column, .. } = edit
            && !seen.insert((*row, column))
        {
            continue;
        }
        kept.push(edit);
    }
    kept.into_iter().rev().cloned().collect()
}
