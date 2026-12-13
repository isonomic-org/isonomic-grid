// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Flexible widths and fitting every column to the width there is.

use grid_layout::{Axis, Track, fit_widths, flex_widths};

const BIG: f32 = 1e9;

fn close(got: &[f32], want: &[f32]) {
    assert_eq!(got.len(), want.len(), "{got:?} against {want:?}");
    for (got, want) in got.iter().zip(want) {
        assert!((got - want).abs() < 0.01, "{got} against {want} in {got:?}");
    }
}

#[test]
fn flexible_columns_share_free_space_by_factor() {
    let tracks = [1.0, 1.0, 2.0].map(|flex| Track::flexible(flex, 0.0, BIG));
    close(&flex_widths(&tracks, 400.0), &[100.0, 100.0, 200.0]);
}

#[test]
fn fixed_columns_take_their_width_first() {
    let tracks = [Track::fixed(150.0, 20.0, BIG), Track::flexible(1.0, 0.0, BIG)];
    close(&flex_widths(&tracks, 400.0), &[150.0, 250.0]);
    // Wider space: only the flexible one grows.
    close(&flex_widths(&tracks, 1000.0), &[150.0, 850.0]);
}

#[test]
fn a_flexible_column_at_its_maximum_gives_the_rest_to_the_others() {
    let tracks = [
        Track::flexible(1.0, 0.0, 150.0),
        Track::flexible(1.0, 0.0, BIG),
        Track::flexible(1.0, 0.0, BIG),
    ];
    close(&flex_widths(&tracks, 600.0), &[150.0, 225.0, 225.0]);
}

#[test]
fn a_flexible_column_at_its_minimum_takes_from_the_others() {
    let tracks = [Track::flexible(1.0, 0.0, BIG), Track::flexible(9.0, 0.0, BIG)];
    let mut held = tracks;
    held[0].min = 100.0;
    close(&flex_widths(&held, 400.0), &[100.0, 300.0]);
}

#[test]
fn minimums_that_do_not_fit_stay_and_the_grid_scrolls() {
    let tracks = [Track::flexible(1.0, 80.0, BIG), Track::flexible(1.0, 80.0, BIG)];
    close(&flex_widths(&tracks, 100.0), &[80.0, 80.0]);
    // A width of zero or one that is not a number divides nothing.
    close(&flex_widths(&tracks, 0.0), &[80.0, 80.0]);
    close(&flex_widths(&tracks, f32::NAN), &[80.0, 80.0]);
    close(&flex_widths(&tracks, f32::INFINITY), &[80.0, 80.0]);
}

#[test]
fn a_fixed_width_out_of_bounds_or_not_a_number_is_held_to_them() {
    let tracks = [Track::fixed(1e30, 20.0, 300.0), Track::fixed(f32::NAN, 20.0, 300.0)];
    close(&flex_widths(&tracks, 400.0), &[300.0, 20.0]);
    // A maximum below the minimum gives way to it.
    close(&flex_widths(&[Track::fixed(10.0, 50.0, 30.0)], 400.0), &[50.0]);
    // Factors that are not numbers, or not above zero, are fixed.
    let odd = [
        Track { width: 40.0, flex: f32::NAN, min: 0.0, max: BIG },
        Track { width: 40.0, flex: -1.0, min: 0.0, max: BIG },
    ];
    close(&flex_widths(&odd, 400.0), &[40.0, 40.0]);
}

#[test]
fn fitting_keeps_proportions() {
    let tracks = [100.0, 100.0, 200.0].map(|width| Track::fixed(width, 10.0, BIG));
    close(&fit_widths(&tracks, 800.0), &[200.0, 200.0, 400.0]);
    close(&fit_widths(&tracks, 200.0), &[50.0, 50.0, 100.0]);
    // One column fills the width.
    close(&fit_widths(&tracks[..1], 333.0), &[333.0]);
}

#[test]
fn fitting_respects_a_minimum() {
    let mut tracks = [100.0, 100.0, 200.0].map(|width| Track::fixed(width, 10.0, BIG));
    tracks[0].min = 150.0;
    let widths = fit_widths(&tracks, 300.0);
    close(&widths, &[150.0, 50.0, 100.0]);
}

#[test]
fn fitting_past_every_maximum_leaves_the_rest_empty() {
    let tracks = [100.0, 100.0].map(|width| Track::fixed(width, 10.0, 150.0));
    close(&fit_widths(&tracks, 1000.0), &[150.0, 150.0]);
}

#[test]
fn fitting_into_nothing_changes_nothing() {
    let tracks = [100.0, 200.0].map(|width| Track::fixed(width, 10.0, BIG));
    close(&fit_widths(&tracks, 0.0), &[100.0, 200.0]);
    close(&fit_widths(&tracks, f32::NAN), &[100.0, 200.0]);
    close(&fit_widths(&tracks, -5.0), &[100.0, 200.0]);
    assert!(fit_widths(&[], 100.0).is_empty());
    assert!(flex_widths(&[], 100.0).is_empty());
}

#[test]
fn two_thousand_columns_fit_into_a_hundred_pixels_at_their_minimums() {
    let tracks: Vec<Track> =
        (0..2_000).map(|at| Track::fixed(20.0 + (at % 7) as f32, 4.0, BIG)).collect();
    let widths = fit_widths(&tracks, 100.0);
    assert!(widths.iter().all(|width| *width == 4.0));
    // And into a wide grid, filling it.
    let widths = fit_widths(&tracks, 100_000.0);
    let total: f32 = widths.iter().sum();
    assert!((total - 100_000.0).abs() < 1.0, "{total}");
    let flexible: Vec<Track> = (0..2_000)
        .map(|at| Track::flexible(1.0 + (at % 3) as f32, 10.0, 30.0 + (at % 50) as f32))
        .collect();
    let widths = flex_widths(&flexible, 50_000.0);
    assert!(widths.iter().zip(&flexible).all(|(w, t)| *w >= t.min && *w <= t.max));
}

#[test]
fn one_width_of_two_thousand_changes_in_place() {
    // The column axis keeps prefix sums: one width changes without
    // building the axis again, and lookups stay logarithmic.
    let mut axis = Axis::variable(vec![80.0; 2_000]);
    axis.set_size(1_000, 200.0);
    assert_eq!(axis.offset(1_001), 1_001.0 * 80.0 + 120.0);
    assert_eq!(axis.index_at(1_000.0 * 80.0 + 150.0), Some(1_000));
    assert_eq!(axis.total(), 2_000.0 * 80.0 + 120.0);
}

#[test]
fn a_capped_column_after_a_fixed_one_gives_the_rest_on() {
    let tracks = [
        Track::flexible(1.0, 2.0, 500.0),
        Track::fixed(8.0, 2.0, 500.0),
        Track::flexible(2.0, 2.0, 40.0),
    ];
    close(&flex_widths(&tracks, 150.0), &[102.0, 8.0, 40.0]);
}
