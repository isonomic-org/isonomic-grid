// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Comparing a frame with its reference image. Renderers differ a
//! little at the edges of glyphs and shapes, so a pixel counts as
//! changed only past a channel tolerance, and a frame fails only past
//! a small share of changed pixels.

use image::{Rgba, RgbaImage};

/// How far a channel may move before its pixel counts as changed.
pub const CHANNEL_TOLERANCE: u8 = 40;
/// The share of changed pixels a frame may have, in millionths.
pub const CHANGED_PER_MILLION: u64 = 600;

/// What a comparison found.
pub struct Outcome {
    pub changed: u64,
    pub total: u64,
    /// The changed pixels in red over a faded copy of the reference.
    pub diff: RgbaImage,
}

impl Outcome {
    pub fn passes(&self) -> bool {
        self.changed * 1_000_000 <= self.total * CHANGED_PER_MILLION
    }
}

/// Compares two frames of the same size; `None` when the sizes differ.
pub fn compare(reference: &RgbaImage, actual: &RgbaImage) -> Option<Outcome> {
    if reference.dimensions() != actual.dimensions() {
        return None;
    }
    let (width, height) = reference.dimensions();
    let mut diff = RgbaImage::new(width, height);
    let mut changed = 0;
    for (x, y, want) in reference.enumerate_pixels() {
        let got = actual.get_pixel(x, y);
        let moved = want.0.iter().zip(got.0).any(|(a, b)| a.abs_diff(b) > CHANNEL_TOLERANCE);
        let faded = |c: u8| 255 - (255 - c) / 4;
        diff.put_pixel(
            x,
            y,
            if moved {
                changed += 1;
                Rgba([255, 0, 0, 255])
            } else {
                Rgba([faded(want.0[0]), faded(want.0[1]), faded(want.0[2]), 255])
            },
        );
    }
    Some(Outcome { changed, total: u64::from(width) * u64::from(height), diff })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn small_moves_pass_and_large_ones_fail() {
        let reference = RgbaImage::from_pixel(100, 100, Rgba([200, 200, 200, 255]));
        let mut near = reference.clone();
        near.put_pixel(1, 1, Rgba([220, 200, 200, 255]));
        let same = compare(&reference, &near).unwrap();
        assert_eq!(same.changed, 0);
        assert!(same.passes());

        let mut few = reference.clone();
        few.put_pixel(1, 1, Rgba([0, 0, 0, 255]));
        let outcome = compare(&reference, &few).unwrap();
        assert_eq!(outcome.changed, 1);
        assert!(outcome.passes(), "one pixel in ten thousand is within the share");

        let mut line = reference.clone();
        for x in 0..100 {
            line.put_pixel(x, 50, Rgba([0, 0, 0, 255]));
        }
        assert!(!compare(&reference, &line).unwrap().passes(), "a line across fails");
        assert!(compare(&reference, &RgbaImage::new(10, 10)).is_none());
    }
}
