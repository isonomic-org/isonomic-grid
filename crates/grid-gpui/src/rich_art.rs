// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Painting the rich display types: stars for a rating, a bar beside
//! its percentage for labelled progress, an avatar with initials for a
//! person, an icon for a file and a thumbnail for an image. Each reads
//! the art worked out from the cell's value and draws; none changes
//! the grid.

use std::sync::Arc;

use ui::{Bounds, Corners, Hsla, Pixels, Window, fill, point, px, size};

use crate::element::HAIRLINE;
use crate::images::ImageState;
use crate::paint::Brush;
use crate::painted::Painted;
use crate::painters::Art;

/// The room between two stars, as a share of a line's height.
const STAR_GAP: f32 = 0.15;
/// What a rating cell's tint is while the pointer is over its star
/// `n` (from 1): this plus `n`.
pub(crate) const STAR_TINT: u8 = 16;
/// The room a labelled bar leaves for its percentage, in lines.
const LABEL_LINES: f32 = 2.75;

/// How far a cell's text starts after its art: an avatar, a file's
/// icon or an image's thumbnail, and a little room.
pub(crate) fn lead(art: Option<&Art>, line: Pixels, padding: Pixels) -> Pixels {
    match art {
        Some(Art::Avatar(..) | Art::File(_) | Art::Image(_)) => line + padding / 2.,
        _ => px(0.),
    }
}

/// Where star `at` (from 0) of a rating sits, from the cell's inner
/// left edge.
pub(crate) fn star_bounds(left: Pixels, top: Pixels, line: Pixels, at: u32) -> Bounds<Pixels> {
    let step = line * (1.0 + STAR_GAP);
    Bounds::new(point(left + step * at as f32, top), size(line, line))
}

/// Paints a cell's rich art, if it has some.
pub(crate) fn paint(cell: &Painted, brush: &Brush, window: &mut Window) {
    let Some(art) = &cell.art else { return };
    let (padding, line) = (brush.padding, brush.line_height);
    let colors = &brush.colors;
    let top = cell.bounds.origin.y + ((cell.bounds.size.height - line) / 2.).max(px(0.));
    let left = cell.bounds.origin.x + padding;
    let inner = (cell.bounds.size.width - padding * 2.).max(px(0.));
    let mask = Some(ui::ContentMask { bounds: cell.bounds });
    window.with_content_mask(mask, |window| match art {
        Art::Rating(filled, max) => {
            // Under the pointer the stars fill up to the one it is on.
            let hovered = cell.tint.checked_sub(STAR_TINT).map(u32::from).filter(|n| *n > 0);
            for at in 0..*max {
                let star = star_bounds(left, top, line, at);
                let (lit, wash) = match hovered {
                    Some(upto) => (at < upto, true),
                    None => (at < *filled, false),
                };
                let color = match (lit, wash) {
                    (true, true) => colors.link,
                    (true, false) => colors.caret,
                    (false, _) => colors.pending,
                };
                paint_star(star, color, window);
            }
        }
        Art::Bar(part) => {
            let width = (inner - line * LABEL_LINES).max(px(0.));
            let height = (line / 3.).max(px(1.));
            let y = top + (line - height) / 2.;
            window
                .paint_quad(fill(Bounds::new(point(left, y), size(width, height)), colors.pending));
            if let Some(part) = part {
                let filled = Bounds::new(point(left, y), size(width * *part, height));
                window.paint_quad(fill(filled, colors.caret));
            }
        }
        Art::Avatar(initials, tone) => {
            let disc = Bounds::new(point(left, top), size(line, line));
            let color = colors.options.get(*tone).copied().unwrap_or(colors.pill);
            let clear = ui::transparent_black();
            let round = ui::quad(disc, line / 2., color, px(0.), clear, ui::BorderStyle::Solid);
            window.paint_quad(round);
            if !initials.is_empty() {
                let run = ui::TextRun {
                    len: initials.len(),
                    font: brush.font.clone(),
                    color: colors.foreground,
                    background_color: None,
                    underline: None,
                    strikethrough: None,
                };
                let small = brush.font_size * 0.75;
                let text = initials.clone().into();
                let glyphs = window.text_system().shape_line(text, small, &[run], None);
                let at = point(left + (line - glyphs.width) / 2., top);
                crate::paint::paint_glyphs(&glyphs, at, line, colors.foreground, window);
            }
        }
        Art::File(_) => {
            // A page with its corner turned.
            let page = Bounds::new(point(left + line * 0.15, top), size(line * 0.7, line));
            window.paint_quad(ui::outline(page, colors.muted, ui::BorderStyle::Solid));
            let corner = line * 0.25;
            let fold = Bounds::new(
                point(page.origin.x + page.size.width - corner, page.origin.y),
                size(corner, corner),
            );
            window.paint_quad(fill(fold, colors.muted));
        }
        Art::Image(state) => {
            let thumb = Bounds::new(point(left, top), size(line, line));
            match state {
                Some(ImageState::Ready(image)) => {
                    let corners = Corners::all(px(2.));
                    _ = window.paint_image(thumb, thumb, corners, Arc::clone(image), 0, false);
                }
                Some(ImageState::Failed) => {
                    // A broken image: a frame crossed through.
                    window.paint_quad(ui::outline(thumb, colors.error, ui::BorderStyle::Solid));
                    let mut path = ui::PathBuilder::stroke(HAIRLINE);
                    path.move_to(thumb.origin);
                    path.line_to(thumb.origin + point(line, line));
                    if let Ok(path) = path.build() {
                        window.paint_path(path, colors.error);
                    }
                }
                _ => window.paint_quad(fill(thumb, colors.pending)),
            }
        }
        _ => {}
    });
}

/// A five-pointed star filling `at`.
fn paint_star(at: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let center = at.center();
    let outer = at.size.height / 2.;
    let inner = outer * 0.45;
    let mut path = ui::PathBuilder::fill();
    for n in 0..10 {
        let radius = if n % 2 == 0 { outer } else { inner };
        let angle = std::f32::consts::PI * (n as f32 / 5.0 - 0.5);
        let corner = center + point(radius * angle.cos(), radius * angle.sin());
        match n {
            0 => path.move_to(corner),
            _ => path.line_to(corner),
        }
    }
    path.close();
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}
