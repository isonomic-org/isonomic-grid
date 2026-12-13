// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The sort mark at the end of a sorted column's title: the component
//! library's arrow icon for the key's direction and, when the view
//! sorts by several keys, the key's priority. The mark keeps its room
//! however narrow the column or long the title: the title is cut
//! before it. The first key's mark is drawn in the text color, later
//! keys' in the muted one.

use grid_core::Direction;
use ui::component::{IconName, IconNamed as _};
use ui::{
    App, Bounds, ContentMask, Pixels, TextRun, TransformationMatrix, Window, point, px, size,
};

use crate::element::Painted;
use crate::lines::{Line, LineCache};
use crate::paint::Brush;
use crate::sorting::SortMark;

/// The priority's shaped digits, if the mark shows one.
fn number(
    mark: &SortMark,
    lines: &mut LineCache,
    brush: &Brush,
    window: &mut Window,
) -> Option<Line> {
    let digits = mark.number()?;
    lines.line(&digits, true, |text| {
        let run = TextRun {
            len: text.len(),
            font: brush.font.clone(),
            color: brush.colors.muted,
            background_color: None,
            underline: None,
            strikethrough: None,
        };
        window.text_system().shape_line(text, brush.font_size, &[run], None)
    })
}

/// The icon's side: the text's size, so it scales with it.
fn icon_side(brush: &Brush) -> Pixels {
    brush.font_size
}

/// How much of a title's width its sort mark takes, the gap before it
/// included; nothing for a cell with no mark.
pub(crate) fn reserve(
    cell: &Painted,
    lines: &mut LineCache,
    brush: &Brush,
    window: &mut Window,
) -> Pixels {
    let Some((_, mark)) = &cell.sort else { return px(0.) };
    let digits = number(mark, lines, brush, window).map_or(px(0.), |line| line.width);
    brush.padding / 2. + icon_side(brush) + digits
}

/// Paints the marks of the header cells, each within what its cell may
/// be drawn in, and gives each mark's column and where its icon went.
pub(crate) fn paint(
    cells: &[Painted],
    lines: &mut LineCache,
    brush: &Brush,
    bounds: Bounds<Pixels>,
    window: &mut Window,
    cx: &App,
) -> Vec<(usize, Bounds<Pixels>)> {
    let mut drawn = Vec::new();
    for cell in cells {
        let Some((column, mark)) = &cell.sort else { continue };
        let digits = number(mark, lines, brush, window);
        let side = icon_side(brush);
        let digits_width = digits.as_ref().map_or(px(0.), |line| line.width);
        let right = cell.bounds.origin.x + cell.bounds.size.width - brush.padding;
        // In a column narrower than the mark, it starts at the cell's
        // own start and is cut at its end.
        let left = (right - digits_width - side).max(cell.bounds.origin.x);
        let top = cell.bounds.origin.y + ((cell.bounds.size.height - side) / 2.).max(px(0.));
        let icon = Bounds::new(point(left, top), size(side, side));
        let color = if mark.priority == 1 { brush.colors.foreground } else { brush.colors.muted };
        let name = match mark.direction {
            Direction::Ascending => IconName::ArrowUp,
            Direction::Descending => IconName::ArrowDown,
        };
        let path = name.path();
        let within = cell.within.intersect(&cell.bounds).intersect(&bounds);
        window.with_content_mask(Some(ContentMask { bounds: within }), |window| {
            if let Some(file) = ui::assets::AllAssets::get(&path) {
                let painted = window.paint_svg(
                    icon,
                    path.clone(),
                    Some(&file.data),
                    TransformationMatrix::default(),
                    color,
                    cx,
                );
                // An icon the renderer cannot take is left out; the
                // title and its number still say the sort.
                drop(painted);
            }
            if let Some(line) = &digits {
                let top = cell.bounds.origin.y
                    + ((cell.bounds.size.height - brush.line_height) / 2.).max(px(0.));
                let at = point(left + side, top);
                crate::paint::paint_line(line, at, brush.line_height, brush.colors.muted, window);
            }
        });
        drawn.push((*column, icon));
    }
    drawn
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn both_arrows_are_in_the_icon_set() {
        for name in [IconName::ArrowUp, IconName::ArrowDown] {
            assert!(ui::assets::AllAssets::get(&name.path()).is_some());
        }
    }
}
