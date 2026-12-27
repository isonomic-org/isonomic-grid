// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Painting what style rules give a cell: a wash behind it, a data bar
//! under its text, and bold text.

use ui::{Bounds, FontWeight, Pixels, TextRun, Window, fill, point, px, size};

use crate::lines::{Line, LineCache};
use crate::paint::Brush;
use crate::style_rules::Styled;

/// Marks a bold line's text in the cache of lines, which is kept by
/// text, so it never stands for the same text in the regular weight.
const STRONG: char = '\u{1}';

/// Paints a rule's wash over the cell and its data bar, from the cell's
/// left, as long as its share, inset by half the padding.
pub(crate) fn under(styled: &Styled, cell: Bounds<Pixels>, padding: Pixels, window: &mut Window) {
    if let Some(wash) = styled.wash {
        window.paint_quad(fill(cell, wash));
    }
    if let Some((color, part)) = styled.bar {
        let inset = padding / 2.;
        let width = (cell.size.width - inset * 2.).max(px(0.)) * part;
        let height = (cell.size.height - inset * 2.).max(px(0.));
        let bar = Bounds::new(cell.origin + point(inset, inset), size(width, height));
        window.paint_quad(fill(bar, color));
    }
}

/// A cell's text shaped bold, kept in the cache apart from the regular.
pub(crate) fn strong_line(
    text: &str,
    lines: &mut LineCache,
    brush: &Brush,
    window: &mut Window,
) -> Option<Line> {
    let key = format!("{STRONG}{text}");
    lines.line(&key, false, |_| {
        let font = ui::Font { weight: FontWeight::BOLD, ..brush.font.clone() };
        let run = TextRun {
            len: text.len(),
            font,
            color: brush.colors.foreground,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        window.text_system().shape_line(text.to_owned().into(), brush.font_size, &[run], None)
    })
}
