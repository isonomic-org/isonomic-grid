// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Painting the cells of one band: their backgrounds, then all their
//! text, then the caret of a cell being edited.
//!
//! The library paints a line of text inside a layer of its own, and
//! placing each layer among what is already painted is most of what a
//! line costs when there are thousands. The cells of a band do not
//! overlap, so their text goes into one layer, glyph by glyph.

use ui::{
    BorderStyle, Bounds, ContentMask, Font, Hsla, Pixels, Point, ShapedLine, TextRun, Window, fill,
    outline, point, px, size,
};

use crate::checkbox::check_box;
use crate::element::{CARET, Colors, HAIRLINE, Painted};
use crate::lines::{CellKey, Line, LineCache};
use crate::painters::{Art, Ink, pills_that_fit, spans_in};

/// What a painter puts under a cell's text: a pill behind each choice.
/// Cut at the cell's edge.
fn art_under_text(
    cell: &Painted,
    line: &ShapedLine,
    origin: Point<Pixels>,
    brush: &Brush,
    shown: usize,
    window: &mut Window,
) {
    let mask = Some(ContentMask { bounds: cell.bounds });
    window.with_content_mask(mask, |window| {
        if let Some(ref art @ Art::Pills(_, ref inks)) = cell.art {
            let pad = brush.padding / 2.;
            for (at, (start, end)) in spans_in(art, &line.text).into_iter().take(shown).enumerate()
            {
                let (from, to) = (line.x_for_index(start), line.x_for_index(end));
                let bounds = Bounds::new(
                    origin + point(from - pad, px(0.)),
                    size(to - from + pad * 2., brush.line_height),
                );
                let clear = ui::transparent_black();
                let (fill, edge) = match inks.get(at).copied().unwrap_or(Ink::Plain) {
                    Ink::Plain => (brush.colors.pill, clear),
                    Ink::Token(color) => (brush.colors.option(color), clear),
                    Ink::Unknown => (clear, brush.colors.muted),
                };
                let width = if edge == clear { px(0.) } else { HAIRLINE };
                let pill =
                    ui::quad(bounds, brush.line_height / 2., fill, width, edge, BorderStyle::Solid);
                window.paint_quad(pill);
            }
        }
    });
}

/// How far a cell's line of text sits below its top: in the middle,
/// whatever the rows' density.
fn top(cell: Bounds<Pixels>, brush: &Brush) -> Pixels {
    ((cell.size.height - brush.line_height) / 2.).max(px(0.))
}

/// What every cell of a frame is painted with.
pub(crate) struct Brush {
    pub colors: Colors,
    pub font: Font,
    pub font_size: Pixels,
    pub line_height: Pixels,
    pub padding: Pixels,
}

/// Paints cells that share a band, so none overlaps another, within
/// `bounds`.
pub(crate) fn paint_band(
    cells: &[Painted],
    lines: &mut LineCache,
    brush: &Brush,
    bounds: Bounds<Pixels>,
    window: &mut Window,
) -> Vec<(CellKey, usize)> {
    // The cells of choices ended with a count, and the count.
    let mut counts = Vec::new();
    for cell in cells {
        let colors = &brush.colors;
        if cell.opaque {
            let under = if cell.header { colors.header } else { colors.background };
            window.paint_quad(fill(cell.bounds, under));
        }
        // A group row's own color, or a stripe, under any other state.
        if let Some(wash) = cell.wash {
            window.paint_quad(fill(cell.bounds, wash));
        }
        // A style rule's wash and data bar, over the row's color.
        if let Some(styled) = &cell.styled {
            crate::style_paint::under(styled, cell.bounds, brush.padding, window);
        }
        if cell.selected {
            window.paint_quad(fill(cell.bounds, brush.colors.selection));
        }
        // A title's washes are over its own background; a group row's
        // over its own.
        let (hover, pressed) = match cell.header {
            true => (colors.header_hover, colors.header_pressed),
            false => (colors.hover, colors.pressed),
        };
        match cell.tint {
            1 => window.paint_quad(fill(cell.bounds, hover)),
            2 => window.paint_quad(fill(cell.bounds, pressed)),
            _ => {}
        }
        match cell.mark {
            1 => window.paint_quad(fill(cell.bounds, brush.colors.flash.opacity(cell.fade))),
            2 => window.paint_quad(fill(cell.bounds, brush.colors.pending)),
            3 => {
                // A refused edit: the rule a refused editor shows.
                let rule = Bounds::new(
                    cell.bounds.origin + point(px(0.), cell.bounds.size.height - CARET),
                    size(cell.bounds.size.width, CARET),
                );
                window.paint_quad(fill(rule, brush.colors.error));
            }
            4 => {
                // A row not loaded yet: a bar where its text will be.
                let inner = cell.bounds.size.width - brush.padding * 2.0;
                let bar = Bounds::new(
                    cell.bounds.origin
                        + point(brush.padding, top(cell.bounds, brush) + brush.line_height * 0.25),
                    size((inner * 0.6).max(px(0.)), brush.line_height * 0.5),
                );
                window.paint_quad(fill(bar, brush.colors.pending));
            }
            _ => {}
        }
        if cell.check.is_some() {
            let square = check_box(cell.bounds, brush.padding, brush.line_height);
            // Under the pointer, the box takes the hover wash and a
            // stronger edge.
            let edge = match cell.tint {
                3 => {
                    window.paint_quad(fill(square, hover));
                    brush.colors.foreground
                }
                _ => brush.colors.muted,
            };
            window.paint_quad(outline(square, edge, BorderStyle::Solid));
        }
        if let Some(art) = &cell.art {
            let (sizes, inks) = (
                (brush.padding, brush.line_height),
                (colors.pending, colors.caret, colors.foreground),
            );
            crate::painters::paint_art(art, cell.bounds, sizes, inks, window);
            crate::rich_art::paint(cell, brush, window);
        }
    }
    // Where the text of a cell being edited was put, and its line.
    let mut edited = None;
    window.paint_layer(bounds, |window| {
        for cell in cells {
            let Some(line) = line_of(cell, lines, brush, window) else { continue };
            let mut origin = cell.bounds.origin + point(brush.padding, top(cell.bounds, brush));
            // An avatar, a file's icon or a thumbnail goes before the text.
            let lead = crate::rich_art::lead(cell.art.as_ref(), brush.line_height, brush.padding);
            origin.x += lead;
            // A sorted title leaves room at its end for the sort mark.
            let mark = crate::sort_marks::reserve(cell, lines, brush, window)
                + crate::link_parts::reserve(cell, brush)
                + lead;
            let inner = cell.bounds.size.width - brush.padding * 2.0 - mark;
            if let Some(edit) = &cell.editing {
                // Text longer than the cell slides left so the caret
                // stays in it.
                let caret = line.x_for_index(edit.caret.min(cell.text.len()));
                origin.x -= (caret - inner + CARET).max(px(0.));
                edited = Some((origin, line.clone()));
            } else if cell.right {
                origin.x += inner - line.width;
            } else if cell.check.is_some() {
                // The mark sits in the middle of its box.
                origin.x += ((brush.line_height - line.width) / 2.).max(px(0.));
            }
            let color = match (cell.header, &cell.art) {
                (true, _) => brush.colors.muted,
                (false, Some(Art::Link(_))) => brush.colors.link,
                _ => cell.styled.and_then(|styled| styled.ink).unwrap_or(brush.colors.foreground),
            };
            // Choices wider than the cell end at the last whole pill,
            // and a count of the rest follows.
            let counted = match (&cell.art, cell.editing.is_none()) {
                (Some(art @ Art::Pills(..)), true) if line.width > inner => {
                    pill_count(&spans_in(art, &line.text), &line, inner, lines, brush, window)
                }
                _ => None,
            };
            if cell.art.is_some() {
                let shown = counted.as_ref().map_or(usize::MAX, |(shown, ..)| *shown);
                art_under_text(cell, &line, origin, brush, shown, window);
            }
            if let (Some((shown, ..)), Some(key)) = (&counted, cell.key) {
                let spans = cell.art.as_ref().map_or(0, |art| spans_in(art, &line.text).len());
                counts.push((key, spans.saturating_sub(*shown)));
            }
            if let Some((_, end, count)) = &counted {
                let pad = brush.padding / 2.;
                let at = origin + point(*end + brush.padding / 4. + pad, px(0.));
                let behind = Bounds::new(
                    at - point(pad, px(0.)),
                    size(count.width + pad * 2., brush.line_height),
                );
                window.with_content_mask(Some(ContentMask { bounds: cell.bounds }), |window| {
                    let round = brush.line_height / 2.;
                    let clear = ui::transparent_black();
                    let solid = BorderStyle::Solid;
                    let pill = ui::quad(behind, round, brush.colors.pill, px(0.), clear, solid);
                    window.paint_quad(pill);
                    paint_glyphs(count, at, brush.line_height, brush.colors.muted, window);
                });
            }
            if cell.wrap && cell.editing.is_none() && cell.art.is_none() {
                let starts = crate::wrap::breaks(&line, f32::from(inner));
                if !starts.is_empty() {
                    crate::wrap_paint::paint(&line, &starts, cell, brush, color, window);
                    continue;
                }
            }
            if line.width > inner || cell.editing.is_some() {
                // Text wider than its cell is cut at the cell's edge,
                // or before a title's sort mark, or after the last pill.
                let mut cut = cell.bounds;
                cut.size.width = (cut.size.width - mark).max(px(0.));
                if let Some((_, end, _)) = &counted {
                    cut.size.width = cut.size.width.min(origin.x + *end - cut.origin.x);
                }
                let mask = Some(ContentMask { bounds: cut });
                window.with_content_mask(mask, |window| {
                    paint_glyphs(&line, origin, brush.line_height, color, window);
                });
            } else {
                paint_glyphs(&line, origin, brush.line_height, color, window);
            }
            if cell.editing.is_none() {
                let shown = line.width.min(inner.max(px(0.)));
                crate::link_parts::paint(cell, origin, shown, brush, window);
            }
        }
    });
    for cell in cells {
        let Some(edit) = &cell.editing else { continue };
        let origin = cell.bounds.origin + point(brush.padding, top(cell.bounds, brush));
        let (origin, line) = edited.take().map_or((origin, None), |(at, line)| (at, Some(line)));
        let x = |index: usize| line.as_ref().map_or(px(0.), |line| line.x_for_index(index));
        let caret = Bounds::new(
            origin + point(x(edit.caret.min(cell.text.len())), px(0.)),
            size(CARET, brush.line_height),
        );
        window.paint_quad(fill(caret, brush.colors.caret));
        if let Some(marked) = &edit.marked {
            // What an input method is still composing is underlined.
            let (from, to) = (x(marked.start), x(marked.end));
            let under = Bounds::new(
                origin + point(from, brush.line_height - HAIRLINE),
                size(to - from, HAIRLINE),
            );
            window.paint_quad(fill(under, brush.colors.foreground));
        }
        let mark = Bounds::new(
            cell.bounds.origin + point(px(0.), cell.bounds.size.height - CARET),
            size(cell.bounds.size.width, CARET),
        );
        let color = if edit.refused { brush.colors.error } else { brush.colors.caret };
        window.paint_quad(fill(mark, color));
    }
    counts
}

/// How many pills of a line too wide for its cell are drawn, where the
/// last of them ends from the line's start, and the count of the rest.
/// None when every pill fits, or not even the first with a count.
fn pill_count(
    spans: &[(usize, usize)],
    line: &ShapedLine,
    inner: Pixels,
    lines: &mut LineCache,
    brush: &Brush,
    window: &mut Window,
) -> Option<(usize, Pixels, Line)> {
    let pad = brush.padding / 2.;
    let ends: Vec<f32> =
        spans.iter().map(|&(_, end)| f32::from(line.x_for_index(end) + pad)).collect();
    // The widest the count can be, so the pills drawn do not depend on
    // the count's own width.
    let widest = shaped(&format!("+{}", spans.len()), lines, brush, window)?;
    let room = widest.width + pad * 2. + brush.padding / 4.;
    let shown = pills_that_fit(&ends, f32::from(inner), f32::from(room));
    if shown == 0 || shown >= spans.len() {
        return None;
    }
    let count = shaped(&format!("+{}", spans.len() - shown), lines, brush, window)?;
    Some((shown, px(ends[shown - 1]), count))
}

/// A body line of text shaped in the grid's font, or the one shaped
/// before for the same text.
fn shaped(text: &str, lines: &mut LineCache, brush: &Brush, window: &mut Window) -> Option<Line> {
    lines.line(text, false, |text| {
        let run = TextRun {
            len: text.len(),
            font: brush.font.clone(),
            color: brush.colors.foreground,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        window.text_system().shape_line(text, brush.font_size, &[run], None)
    })
}

/// A cell's shaped text: the line it was last drawn with, or one found
/// by its text, or a new one if this frame may still shape it.
fn line_of(
    cell: &Painted,
    lines: &mut LineCache,
    brush: &Brush,
    window: &mut Window,
) -> Option<Line> {
    if let Some(line) = &cell.line {
        return Some(line.clone());
    }
    if cell.text.is_empty() {
        return None;
    }
    if cell.styled.is_some_and(|styled| styled.strong) {
        return crate::style_paint::strong_line(&cell.text, lines, brush, window);
    }
    let line = lines.line(&cell.text, cell.header, |text| {
        let run = TextRun {
            len: text.len(),
            font: brush.font.clone(),
            color: if cell.header { brush.colors.muted } else { brush.colors.foreground },
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        window.text_system().shape_line(text, brush.font_size, &[run], None)
    })?;
    if let Some(key) = cell.key {
        lines.keep(key, line.clone());
    }
    Some(line)
}

/// Paints a line's glyphs from its top left corner, centered in the
/// line height as the library centers them.
pub(crate) fn paint_line(
    line: &ShapedLine,
    origin: Point<Pixels>,
    line_height: Pixels,
    color: Hsla,
    window: &mut Window,
) {
    paint_glyphs(line, origin, line_height, color, window);
}

pub(crate) fn paint_glyphs(
    line: &ShapedLine,
    origin: Point<Pixels>,
    line_height: Pixels,
    color: Hsla,
    window: &mut Window,
) {
    let top = (line_height - line.ascent - line.descent) / 2.;
    let baseline = origin + point(px(0.), top + line.ascent);
    for run in &line.runs {
        for glyph in &run.glyphs {
            let at = baseline + glyph.position;
            // A glyph that cannot be drawn is left out; the rest are.
            let _ = if glyph.is_emoji {
                window.paint_emoji(at, run.font_id, glyph.id, line.font_size)
            } else {
                window.paint_glyph(at, run.font_id, glyph.id, line.font_size, color)
            };
        }
    }
}
