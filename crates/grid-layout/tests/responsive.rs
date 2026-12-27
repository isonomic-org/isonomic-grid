// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Columns folding away on narrow widths.

use grid_layout::folded_columns;

#[test]
fn the_lowest_priority_folds_first() {
    let widths = [200.0, 200.0, 200.0];
    let priorities = [Some(1), Some(3), Some(2)];
    let none = [false; 3];
    assert_eq!(folded_columns(&widths, &priorities, &none, 450.0, 0.0), [false, true, false]);
    assert_eq!(folded_columns(&widths, &priorities, &none, 300.0, 0.0), [false, true, true]);
    assert_eq!(folded_columns(&widths, &priorities, &none, 600.0, 0.0), [false; 3]);
}

#[test]
fn columns_without_a_priority_never_fold() {
    let widths = [200.0, 200.0, 200.0];
    let priorities = [None, Some(1), None];
    let folded = folded_columns(&widths, &priorities, &[false; 3], 100.0, 0.0);
    assert_eq!(folded, [false, true, false]);
}

#[test]
fn of_two_alike_the_later_folds_first() {
    let widths = [100.0, 100.0, 100.0];
    let priorities = [Some(2), Some(2), Some(2)];
    let folded = folded_columns(&widths, &priorities, &[false; 3], 250.0, 0.0);
    assert_eq!(folded, [false, false, true]);
}

#[test]
fn a_width_wavering_about_the_fold_does_not_unfold_each_frame() {
    let widths = [200.0, 200.0, 200.0];
    let priorities = [Some(1), Some(3), Some(2)];
    let mut folded = vec![false; 3];
    let mut flips = 0;
    for frame in 0..100 {
        let width = 600.0 + if frame % 2 == 0 { -4.0 } else { 4.0 };
        let next = folded_columns(&widths, &priorities, &folded, width, 16.0);
        flips += usize::from(next != folded);
        folded = next;
    }
    // Folded once, at the first narrow frame, and kept folded.
    assert_eq!(flips, 1);
    assert_eq!(folded, [false, true, false]);
    // Wide enough with room to spare, it comes back.
    assert_eq!(folded_columns(&widths, &priorities, &folded, 620.0, 16.0), [false; 3]);
}

#[test]
fn widening_restores_in_priority_order() {
    let widths = [200.0, 200.0, 200.0];
    let priorities = [Some(1), Some(3), Some(2)];
    let both = [false, true, true];
    assert_eq!(folded_columns(&widths, &priorities, &both, 420.0, 16.0), [false, true, false]);
}
