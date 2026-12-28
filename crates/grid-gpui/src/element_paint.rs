// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Painting what the grid element laid out in its prepaint.

use ui::{
    App, Bounds, ContentMask, DispatchPhase, Hitbox, MouseMoveEvent, MouseUpEvent, Pixels, Window,
    fill, px, quad, size,
};

use crate::element::{CARET, GridElement, NEW_LINES_PER_FRAME, PADDING_REMS, Painted};
use crate::lines::Face;
use crate::paint::{Brush, paint_band};

pub(crate) fn paint(
    element: &mut GridElement,
    bounds: Bounds<Pixels>,
    cells: &mut [Painted],
    hitbox: &mut Hitbox,
    window: &mut Window,
    cx: &mut App,
) {
    window.set_cursor_style(element.cursor, hitbox);
    crate::touch::listen(&element.view, hitbox, window);
    let colors = element.colors;
    let style = window.text_style();
    let font_size = style.font_size.to_pixels(window.rem_size());
    let line_height = window.line_height();
    let padding = window.rem_size() * PADDING_REMS;
    let brush = Brush { colors, font: style.font(), font_size, line_height, padding };
    // A drag of a column edge follows the pointer wherever it goes,
    // so the view hears every move and release in the window.
    let view = element.view.clone();
    window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
        if phase == DispatchPhase::Bubble {
            view.update(cx, |view, cx| view.mouse_move(event, window, cx));
        }
    });
    let view = element.view.clone();
    window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
        if phase == DispatchPhase::Bubble {
            view.update(cx, |view, cx| view.mouse_up(cx));
        }
    });
    let mut frame = element.frame.borrow_mut();
    let frame = &mut *frame;
    frame.lines.set_face(Face {
        font: style.font(),
        size: font_size,
        text: colors.foreground,
        header: colors.muted,
    });
    frame.lines.begin_frame(NEW_LINES_PER_FRAME, cells.len());
    window.with_content_mask(Some(ContentMask { bounds }), |window| {
        window.paint_quad(fill(bounds, colors.background));
        // The header strip, all of it: past the last column, and where
        // a column has no group at a level.
        if let Some(layout) = frame.layout.as_ref().filter(|_| colors.header != colors.background) {
            let strip = Bounds::new(bounds.origin, size(bounds.size.width, px(layout.header)));
            window.paint_quad(fill(strip, colors.header));
        }
        frame.pill_counts.clear();
        for band in cells.chunk_by(|one, next| one.band == next.band) {
            let counts = paint_band(band, &mut frame.lines, &brush, bounds, window);
            frame.pill_counts.extend(counts);
        }
        frame.sort_marks =
            crate::sort_marks::paint(cells, &mut frame.lines, &brush, bounds, window, cx);
        frame.lines.end_frame();
        if frame.lines.deferred() > 0 {
            // Some text is still to be shaped: draw again.
            window.request_animation_frame();
        }
        for rule in &frame.rules {
            window.paint_quad(fill(*rule, colors.border));
        }
        for rule in &frame.group_rules {
            window.paint_quad(fill(*rule, colors.group_line));
        }
        for (rule, within) in &frame.borders {
            let mask = Some(ContentMask { bounds: within.intersect(&bounds) });
            window.with_content_mask(mask, |window| window.paint_quad(fill(*rule, colors.border)));
        }
        let (tint, focused) = (element.tint, element.focus.is_focused(window));
        let held = (tint.check, tint.check_held);
        crate::gutter::paint(&frame.gutter, held, &colors, (padding, line_height), focused, window);
        let held = (element.tint.number, element.tint.number_held);
        crate::row_numbers::paint(&frame.numbers, held, &colors, padding, window, cx);
        // The active cell's outline goes over the rules around it.
        for cell in cells.iter().filter(|cell| cell.active && cell.editing.is_none()) {
            let color = if focused { colors.caret } else { colors.muted };
            let clear = ui::transparent_black();
            let outline = quad(cell.bounds, px(0.), clear, CARET, color, Default::default());
            let mask = Some(ContentMask { bounds: cell.within.intersect(&bounds) });
            window.with_content_mask(mask, |window| window.paint_quad(outline));
        }
        let handler = ui::ElementInputHandler::new(bounds, element.view.clone());
        window.handle_input(&element.focus, handler, cx);
    });
}
