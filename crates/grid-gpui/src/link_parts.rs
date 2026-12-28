// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A link cell's parts: its text, underlined only while the pointer
//! is over it, and a small open icon after it, shown while the pointer
//! is over the cell's link and on the active cell. A press on the icon
//! opens the link through the host; over a link that would be refused
//! the icon is muted and the pointer shows it is not allowed.

use grid_interact::Cell;
use ui::{Bounds, Context, CursorStyle, Hsla, Pixels, Point, Window, fill, point, px, size};

use crate::element::HAIRLINE;
use crate::paint::Brush;
use crate::painted::Painted;
use crate::painters::Art;
use crate::view::GridView;

/// How tall a link's open icon is, as a share of a line's height.
const ICON_SHARE: f32 = 0.75;

/// What a link cell answers the pointer with, as its tint: 2 for its
/// text under the pointer, 3 for its text with the command key held
/// (a press opens it), 4 for its open icon under the pointer.
pub(crate) const TEXT_TINT: u8 = 2;
pub(crate) const ICON_TINT: u8 = 4;

/// The open icon's side and the room before it, for a line's height
/// and the cells' padding.
fn icon_size(line: Pixels, padding: Pixels) -> (Pixels, Pixels) {
    (line * ICON_SHARE, padding / 2.)
}

/// How much of a link cell's width its open icon takes from the text,
/// when the icon is shown; nothing for any other cell.
pub(crate) fn reserve(cell: &Painted, brush: &Brush) -> Pixels {
    match cell.art {
        Some(Art::Link(_)) if shows_icon(cell) => {
            let (side, gap) = icon_size(brush.line_height, brush.padding);
            side + gap
        }
        _ => px(0.),
    }
}

/// Whether a link cell shows its open icon: while the pointer is over
/// its link, and on the active cell.
fn shows_icon(cell: &Painted) -> bool {
    cell.tint >= TEXT_TINT || cell.active
}

/// Where a link's open icon is, after `shown` of its text drawn from
/// `origin`, a line tall.
fn icon_bounds(
    origin: Point<Pixels>,
    shown: Pixels,
    line: Pixels,
    padding: Pixels,
) -> Bounds<Pixels> {
    let (side, gap) = icon_size(line, padding);
    Bounds::new(origin + point(shown + gap, (line - side) / 2.), size(side, side))
}

/// Paints a link cell's underline under its text and, after the text,
/// its open icon, when they show. `shown` is how much of the text
/// was drawn.
pub(crate) fn paint(
    cell: &Painted,
    origin: Point<Pixels>,
    shown: Pixels,
    brush: &Brush,
    window: &mut Window,
) {
    let Some(Art::Link(opens)) = cell.art else { return };
    let colors = &brush.colors;
    if cell.tint >= TEXT_TINT {
        // The command key held makes the line heavier.
        let thick = if cell.tint == 3 { HAIRLINE * 2. } else { HAIRLINE };
        let y = origin.y + brush.line_height - thick;
        window.paint_quad(fill(Bounds::new(point(origin.x, y), size(shown, thick)), colors.link));
    }
    if !shows_icon(cell) {
        return;
    }
    let icon = icon_bounds(origin, shown, brush.line_height, brush.padding);
    if cell.tint == ICON_TINT {
        let wash = if opens { colors.hover } else { colors.pressed };
        window.paint_quad(ui::quad(
            icon.dilate(px(2.)),
            px(2.),
            wash,
            px(0.),
            ui::transparent_black(),
            ui::BorderStyle::Solid,
        ));
    }
    let color = if opens { colors.link } else { colors.muted };
    arrow(icon, color, window);
}

/// An arrow out of a box's corner, up and to the right.
fn arrow(at: Bounds<Pixels>, color: Hsla, window: &mut Window) {
    let stroke = (at.size.height / 8.).max(HAIRLINE);
    let (left, top) = (at.origin.x, at.origin.y);
    let (right, bottom) = (left + at.size.width, top + at.size.height);
    let head = at.size.width * 0.45;
    let mut path = ui::PathBuilder::stroke(stroke);
    path.move_to(point(left + stroke, bottom - stroke));
    path.line_to(point(right - stroke, top + stroke));
    path.move_to(point(right - stroke - head, top + stroke));
    path.line_to(point(right - stroke, top + stroke));
    path.line_to(point(right - stroke, top + stroke + head));
    if let Ok(path) = path.build() {
        window.paint_path(path, color);
    }
}

impl GridView {
    /// The link cell under the pointer, whether the pointer is on its
    /// open icon rather than its text, and whether the link would
    /// open; `None` off any link.
    pub(crate) fn link_part(
        &self,
        row: usize,
        column: usize,
        at: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<(Cell, bool, bool)> {
        let text = self.link_at(row, column, window, cx)?;
        let opens = self.state.update(cx, |state, _| state.link_opens(row, column));
        let cell = Cell { row, column };
        let padding = window.rem_size() * crate::element::PADDING_REMS;
        let (side, gap) = icon_size(text.size.height, padding);
        let room = self.cell_bounds(row, column)?.size.width - padding * 2. - side - gap;
        let shown = text.size.width.min(room.max(px(0.)));
        let icon = icon_bounds(text.origin, shown, text.size.height, padding).dilate(px(2.));
        if icon.contains(&at) {
            return Some((cell, true, opens));
        }
        text.contains(&at).then_some((cell, false, opens))
    }

    /// The pointer over a link's open icon: the pointing hand, or not
    /// allowed when the link would be refused.
    pub(crate) fn link_cursor(&self) -> Option<CursorStyle> {
        let (_, true, opens) = self.over_link? else { return None };
        Some(if opens { CursorStyle::PointingHand } else { CursorStyle::OperationNotAllowed })
    }

    /// The link under the pointer as a tint knows it.
    pub(crate) fn link_tint(&self) -> Option<(Cell, bool)> {
        self.over_link.map(|(cell, icon, _)| (cell, icon))
    }

    /// A press on a link's open icon opens the link, as a press with
    /// the command key on its text does. Says whether it was one.
    pub(crate) fn press_link_icon(
        &mut self,
        row: usize,
        column: usize,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.over_link.is_none_or(|(at, icon, _)| at != Cell { row, column } || !icon) {
            return false;
        }
        self.state.update(cx, |state, cx| state.open_link(row, column, cx));
        true
    }
}
