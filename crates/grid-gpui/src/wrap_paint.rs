// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Painting a wrapped cell: its one shaped line drawn a stretch at a
//! time, each stretch on a line of its own, the lines centered in the
//! cell and cut at its edges.

use ui::{ContentMask, Hsla, Pixels, ShapedLine, Window, point, px};

use crate::paint::Brush;
use crate::painted::Painted;

/// Paints `line` broken before each of `starts`, by byte index.
pub(crate) fn paint(
    line: &ShapedLine,
    starts: &[usize],
    cell: &Painted,
    brush: &Brush,
    color: Hsla,
    window: &mut Window,
) {
    let height = brush.line_height;
    let block = height * (starts.len() + 1) as f32;
    let room = cell.bounds.size.height;
    // Centered when they fit; from the top, under its padding, when not.
    let first = ((room - block) / 2.).max(((room - height) / 2.).min(brush.padding)).max(px(0.));
    let ends: Vec<usize> = starts.iter().copied().chain([line.text.len()]).collect();
    let stops = crate::wrap::stops(line);
    let x = |at: usize| match stops.binary_search_by_key(&at, |(index, _)| *index) {
        Ok(found) => stops[found].1,
        Err(next) => stops.get(next).map_or(f32::from(line.width), |(_, x)| *x),
    };
    let lift = (height - line.ascent - line.descent) / 2. + line.ascent;
    window.with_content_mask(Some(ContentMask { bounds: cell.bounds }), |window| {
        let mut from = 0;
        for (number, end) in ends.iter().enumerate() {
            let top: Pixels = cell.bounds.top() + first + height * number as f32;
            if top >= cell.bounds.bottom() {
                break;
            }
            let left = cell.bounds.left() + brush.padding - px(x(from));
            let baseline = point(left, top + lift);
            for run in &line.runs {
                for glyph in run.glyphs.iter().filter(|glyph| (from..*end).contains(&glyph.index)) {
                    let at = baseline + glyph.position;
                    let _ = if glyph.is_emoji {
                        window.paint_emoji(at, run.font_id, glyph.id, line.font_size)
                    } else {
                        window.paint_glyph(at, run.font_id, glyph.id, line.font_size, color)
                    };
                }
            }
            from = *end;
        }
    });
}
