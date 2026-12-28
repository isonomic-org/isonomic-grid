// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which columns fold away when a grid is too narrow for them all.

/// Which columns fold away to fit `available`: each column's width,
/// its priority (`None` never folds, as a pinned column; a larger
/// number folds sooner, and of two alike the later one first), and
/// which columns are folded now. Columns fold until the rest fit or
/// none is left to fold.
///
/// A folded column comes back only when the rest fit with `slack` to
/// spare, so a width that wavers about where a column folds does not
/// fold and unfold it each frame.
pub fn folded_columns(
    widths: &[f32],
    priorities: &[Option<u32>],
    folded: &[bool],
    available: f32,
    slack: f32,
) -> Vec<bool> {
    let loose = fold(widths, priorities, available);
    let tight = fold(widths, priorities, available - slack.max(0.0));
    (0..widths.len())
        .map(|at| match folded.get(at) {
            Some(true) => tight[at],
            _ => loose[at],
        })
        .collect()
}

/// The columns to fold so the rest fit in `available`, lowest priority
/// first.
fn fold(widths: &[f32], priorities: &[Option<u32>], available: f32) -> Vec<bool> {
    let width = |at: usize| widths[at].max(0.0);
    let mut total: f32 = (0..widths.len()).map(width).sum();
    let mut order: Vec<(u32, usize)> = (0..widths.len())
        .filter_map(|at| Some((priorities.get(at).copied().flatten()?, at)))
        .collect();
    order.sort_unstable_by(|a, b| b.cmp(a));
    let mut out = vec![false; widths.len()];
    for (_, at) in order {
        if total <= available {
            break;
        }
        out[at] = true;
        total -= width(at);
    }
    out
}
