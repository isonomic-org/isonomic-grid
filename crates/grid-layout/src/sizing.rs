// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Column widths worked out from the width there is: flexible columns
//! share what fixed ones leave, and a fit scales every column to fill
//! the width. Arithmetic over the tracks; the units are the caller's.

/// One column's width as asked: its width, its flex factor (zero for
/// a fixed column) and its bounds.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub struct Track {
    /// The width it has, or starts from.
    pub width: f32,
    /// Its share of the free width; zero or less is fixed.
    pub flex: f32,
    /// The narrowest it can be.
    pub min: f32,
    /// The widest it can be.
    pub max: f32,
}

impl Track {
    /// A fixed track.
    pub fn fixed(width: f32, min: f32, max: f32) -> Self {
        Self { width, flex: 0.0, min, max }
    }

    /// A flexible track with this factor.
    pub fn flexible(flex: f32, min: f32, max: f32) -> Self {
        Self { width: min, flex, min, max }
    }

    fn bounds(&self) -> (f32, f32) {
        let min = if self.min.is_finite() { self.min.max(0.0) } else { 0.0 };
        let max = if self.max.is_finite() { self.max.max(min) } else { f32::MAX };
        (min, max)
    }

    fn clamped(&self) -> f32 {
        let (min, max) = self.bounds();
        if self.width.is_finite() { self.width.clamp(min, max) } else { min }
    }

    fn is_flexible(&self) -> bool {
        self.flex.is_finite() && self.flex > 0.0
    }
}

/// The widths of the tracks in `available`: fixed tracks keep their
/// width within their bounds; flexible ones share what is left in
/// proportion to their factors, each within its bounds, what one cannot
/// take going to the others. When the minimums do not fit, flexible
/// tracks are at their minimums and the total is wider than the space.
///
/// ```
/// use grid_layout::{Track, flex_widths};
///
/// let tracks = [
///     Track::flexible(1.0, 0.0, 1e9),
///     Track::flexible(1.0, 0.0, 1e9),
///     Track::flexible(2.0, 0.0, 1e9),
/// ];
/// assert_eq!(flex_widths(&tracks, 400.0), [100.0, 100.0, 200.0]);
/// ```
pub fn flex_widths(tracks: &[Track], available: f32) -> Vec<f32> {
    let mut widths: Vec<f32> = tracks.iter().map(Track::clamped).collect();
    let flexible: Vec<usize> = (0..tracks.len()).filter(|at| tracks[*at].is_flexible()).collect();
    if flexible.is_empty() {
        return widths;
    }
    let fixed: f64 = (0..tracks.len())
        .filter(|at| !tracks[*at].is_flexible())
        .map(|at| f64::from(widths[at]))
        .sum();
    let free = if available.is_finite() { f64::from(available) - fixed } else { 0.0 };
    let weights: Vec<f64> = flexible.iter().map(|at| f64::from(tracks[*at].flex)).collect();
    share(tracks, &flexible, &weights, free, &mut widths);
    widths
}

/// The widths that fill `available` with every track: each keeps its
/// share of the total it has now, within its bounds, what one cannot
/// take going to the others. When the minimums do not fit, tracks are
/// at their minimums; when every track is at its maximum, the rest of
/// the space is left empty. A width of zero or one that is not a
/// number changes nothing.
///
/// ```
/// use grid_layout::{Track, fit_widths};
///
/// let tracks = [100.0, 100.0, 200.0].map(|width| Track::fixed(width, 10.0, 1e9));
/// assert_eq!(fit_widths(&tracks, 800.0), [200.0, 200.0, 400.0]);
/// ```
pub fn fit_widths(tracks: &[Track], available: f32) -> Vec<f32> {
    let mut widths: Vec<f32> = tracks.iter().map(Track::clamped).collect();
    if !available.is_finite() || available <= 0.0 {
        return widths;
    }
    let all: Vec<usize> = (0..tracks.len()).collect();
    let weights: Vec<f64> =
        widths.iter().map(|width| f64::from(width.max(f32::MIN_POSITIVE))).collect();
    share(tracks, &all, &weights, f64::from(available), &mut widths);
    widths
}

/// Shares `free` among the tracks at `among` by `weights`, each within
/// its bounds: when the shares cut to their bounds give out more than
/// there is, those held up at their minimums are kept there; when less,
/// those held down at their maximums; and the rest is shared again,
/// until every share fits (at most one round per track).
fn share(tracks: &[Track], among: &[usize], weights: &[f64], free: f64, widths: &mut [f32]) {
    let bounds: Vec<(f32, f32)> = among.iter().map(|at| tracks[*at].bounds()).collect();
    let mut held: Vec<Option<f32>> = vec![None; among.len()];
    let tolerance = 1e-3 * free.abs().max(1.0);
    for _ in 0..=among.len() {
        let taken: f64 = held.iter().flatten().map(|width| f64::from(*width)).sum();
        let open = || (0..among.len()).filter(|i| held[*i].is_none());
        let weight: f64 = open().map(|i| weights[i]).sum();
        let left = (free - taken).max(0.0);
        let mut wants = vec![0.0f64; among.len()];
        let mut sizes: Vec<f32> = held.iter().map(|width| width.unwrap_or(0.0)).collect();
        let mut over = 0.0f64;
        for i in open().collect::<Vec<_>>() {
            wants[i] = if weight > 0.0 { left * weights[i] / weight } else { 0.0 };
            let (min, max) = bounds[i];
            sizes[i] = (wants[i] as f32).clamp(min, max);
            over += f64::from(sizes[i]) - wants[i];
        }
        let mut moved = false;
        for i in open().collect::<Vec<_>>() {
            // A share cut by a bound, not by rounding to `f32`.
            let cut = f64::from(sizes[i]) - wants[i];
            let slack = 1e-4 * wants[i].abs().max(1.0);
            let raised = over > tolerance && cut > slack;
            let lowered = over < -tolerance && cut < -slack;
            if raised || lowered {
                held[i] = Some(sizes[i]);
                moved = true;
            }
        }
        if !moved {
            for (i, at) in among.iter().enumerate() {
                widths[*at] = sizes[i];
            }
            return;
        }
    }
    for (i, at) in among.iter().enumerate() {
        widths[*at] = held[i].unwrap_or(bounds[i].0);
    }
}
