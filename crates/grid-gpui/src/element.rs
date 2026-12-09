// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The one element that paints a grid. It asks the layout which rows
//! and columns are visible, reads just those cells, and paints them.

use grid_interact::{Cell, Mark};
use grid_layout::{Axis, Band, GridLayout, Viewport};
use ui::{
    App, Bounds, ContentMask, CursorStyle, DispatchPhase, Element, ElementId, Entity,
    GlobalElementId, Hitbox, HitboxBehavior, InspectorElementId, IntoElement, LayoutId,
    MouseMoveEvent, MouseUpEvent, Pixels, Style, Window, fill, point, px, quad, relative, size,
};

use crate::lines::Face;
use crate::paint::{Brush, paint_band};
use crate::state::GridState;

/// The line between rows.
pub(crate) const HAIRLINE: Pixels = px(1.);
/// The caret, and the rule under a cell being edited.
pub(crate) const CARET: Pixels = px(2.);
/// The most lines of text never seen before that one frame shapes.
/// The rest are left for the frames that follow.
const NEW_LINES_PER_FRAME: usize = 256;
/// Cell padding, as a share of the root font size.
pub(crate) const PADDING_REMS: f32 = 0.375;

pub use crate::frame::{Frame, SharedFrame};

pub(crate) use crate::painted::{Colors, EditPaint, Painted, Tint, slots};

pub struct GridElement {
    pub view: Entity<crate::view::GridView>,
    pub focus: ui::FocusHandle,
    pub state: Entity<GridState>,
    pub frame: SharedFrame,
    pub scroll: crate::scroll::GridScrollHandle,
    /// The cursor over the grid, from what the pointer is on or doing.
    pub cursor: CursorStyle,
    pub tint: Tint,
    pub colors: Colors,
    /// Scroll the active cell into view in this frame's bounds before
    /// drawing, as when a bar above the grid takes room from it.
    pub reveal: bool,
}

impl IntoElement for GridElement {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl Element for GridElement {
    type RequestLayoutState = ();
    type PrepaintState = (Vec<Painted>, Hitbox);

    fn id(&self) -> Option<ElementId> {
        // An ID and a role put the cells in the accessibility tree.
        Some("cells".into())
    }

    fn a11y_role(&self) -> Option<ui::a11y::Role> {
        Some(ui::a11y::Role::Grid)
    }

    fn a11y_synthetic_children(
        &mut self,
        _: &mut Self::PrepaintState,
        builder: &mut ui::a11y::A11ySubtreeBuilder,
    ) {
        let frame = self.frame.borrow();
        crate::a11y::give(&frame.nodes, frame.counts, frame.scale, builder);
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.size.height = relative(1.).into();
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> (Vec<Painted>, Hitbox) {
        let rem = f32::from(window.rem_size());
        let padding = self.state.read(cx).row_padding_rems();
        let row_height = f32::from(window.line_height()) + 2.0 * padding * rem;
        let at = |x: f32, y: f32, w: f32, h: f32| {
            Bounds::new(bounds.origin + point(px(x), px(y)), size(px(w), px(h)))
        };
        let moved = self.scroll.take_moved();
        let mut rules = Vec::new();
        let mut boxes = Vec::new();
        let mut frame = self.frame.borrow_mut();
        let lines = &mut frame.lines;
        let (cells, layout, viewport, page, spans) = self.state.update(cx, |state, _| {
            // A scrollbar that was dragged since the last frame says
            // where to be; the layout below clamps what it asked for.
            if let Some(x) = moved.0 {
                state.scroll.0 = x.max(0.0);
            }
            if let Some(y) = moved.1 {
                state.scroll.1 = y.max(0.0);
            }
            let layout = GridLayout {
                rows: state.row_axis(row_height, rem),
                columns: Axis::variable(state.widths().iter().map(|rems| rems * rem).collect()),
                row_pins: state.row_pins,
                column_pins: state.column_pins,
                // A row of titles under a row per level of column groups.
                header: row_height * (1 + state.header_levels()) as f32,
            };
            let mut viewport = Viewport {
                width: f32::from(bounds.size.width),
                height: f32::from(bounds.size.height),
                scroll_x: state.scroll.0,
                scroll_y: state.scroll.1,
            };
            if self.reveal {
                let active = state.selection().active;
                let (x, y) = layout.reveal_cell(&viewport, (active.row, active.column), row_height);
                state.scroll = (x.max(0.0), y.max(0.0));
                (viewport.scroll_x, viewport.scroll_y) = state.scroll;
            }
            crate::anchor::follow(state, &layout, &mut viewport);
            let row_bands = layout.visible_rows(&viewport);
            let column_bands = layout.visible_columns(&viewport);
            let page = row_bands[1].indices.len();
            let columns: Vec<_> =
                column_bands.iter().flat_map(|band| slots(band, &layout.columns)).collect();
            let rows = state.row_slots(&row_bands, &layout.rows, (row_height, layout.header));
            let mut cells = Vec::with_capacity((rows.len() + 1) * columns.len());
            // Scrolling cells first, pinned ones after, so pinned
            // cells paint over what scrolls beneath them.
            let right_edge = columns.iter().map(|(_, x, width, _)| x + width).fold(0.0, f32::max);
            // The part of the view that scrolls, between the pinned bands.
            let ends = |bands: &[Band; 3], axis: &Axis, start: f32, extent: f32| {
                let lead =
                    slots(&bands[0], axis).last().map_or(start, |(_, at, size, _)| at + size);
                let tail = if bands[2].indices.is_empty() { extent } else { bands[2].start };
                (lead, tail.max(lead))
            };
            let (left, right) = ends(&column_bands, &layout.columns, 0.0, viewport.width);
            let (top, bottom) = ends(&row_bands, &layout.rows, layout.header, viewport.height);
            let clip = |column_pinned: bool, row_pinned: bool| {
                let (x, width) =
                    if column_pinned { (0.0, viewport.width) } else { (left, right - left) };
                let (y, height) =
                    if row_pinned { (0.0, viewport.height) } else { (top, bottom - top) };
                at(x, y, width, height)
            };
            // Read once what every cell would otherwise ask for again.
            let editing = state.editing().cloned();
            let marked = !state.marks.is_empty();
            let selection = state.selection().clone();
            let numeric: Vec<bool> =
                columns.iter().map(|(column, ..)| state.is_numeric(*column)).collect();
            let checks: Vec<bool> =
                columns.iter().map(|(column, ..)| state.is_check(*column)).collect();
            let groups: Vec<bool> = rows.iter().map(|(row, ..)| state.is_group(*row)).collect();
            // Where each group row's figures start: its first cell runs
            // up to them, or across the grid when it has none.
            let figured: Vec<Vec<bool>> = (rows.iter().zip(&groups))
                .map(|((row, ..), group)| {
                    let has = |(column, ..): &(usize, f32, f32, bool)| {
                        *group && state.group_figures(*row, *column).is_some()
                    };
                    columns.iter().map(has).collect()
                })
                .collect();
            let ids: Vec<_> = rows.iter().map(|(row, ..)| state.row_id(*row)).collect();
            lines.use_data(state.data_version());
            state.show_rows(row_bands[1].indices.clone());
            for layer in 0..=2 {
                for ((((row, y, height, row_pinned), group), id), figured) in
                    rows.iter().zip(&groups).zip(&ids).zip(&figured)
                {
                    let first = figured.iter().skip(1).position(|has| *has);
                    let edge = first.map_or(right_edge, |at| columns[at + 1].1);
                    for (position, (column, x, width, column_pinned)) in columns.iter().enumerate()
                    {
                        if u8::from(*row_pinned) + u8::from(*column_pinned) != layer {
                            continue;
                        }
                        // A group row is one cell as wide as the grid, up
                        // to the cells of its figures.
                        if *group && position > 0 && !figured[position] {
                            continue;
                        }
                        let width =
                            if *group && position == 0 { (edge - x).max(*width) } else { *width };
                        let cell = Cell { row: *row, column: *column };
                        let editing = editing
                            .as_ref()
                            .filter(|editing| editing.cell == cell && editing.is_shown());
                        let check = (checks[position] && !*group && editing.is_none())
                            .then(|| state.is_checked(*row, *column));
                        if let Some(checked) = check {
                            boxes.push((cell, checked));
                        }
                        // A cell drawn a moment ago still has its line;
                        // its text is not even read again.
                        let key = match (editing, id, state.columns.get(*column)) {
                            (None, Some(id), Some(schema)) if check.is_none() => {
                                Some((*id, *schema))
                            }
                            _ => None,
                        };
                        let line = key.and_then(|key| lines.cell(key));
                        let mut text = match (editing, &line) {
                            _ if check.is_some() => crate::checkbox::mark(check),
                            (Some(editing), _) => editing.text().to_owned(),
                            (None, Some(_)) => String::new(),
                            (None, None) => state.cell_text(*row, *column),
                        };
                        if text.contains(['\n', '\r']) {
                            text = text.replace(['\n', '\r'], " ");
                        }
                        let mark = match (marked, id, state.columns.get(*column)) {
                            (true, Some(id), Some(schema)) => {
                                let spec = &state.table().specs()[*schema];
                                match state.marks.mark(*id, &spec.id, state.now) {
                                    Some(Mark::Flash) => 1,
                                    Some(Mark::Pending) => 2,
                                    Some(Mark::Failed(_)) => 3,
                                    None => 0,
                                }
                            }
                            (_, None, _) if !*group && state.is_paged() => 4,
                            _ => 0,
                        };
                        cells.push(Painted {
                            mark,
                            check,
                            editing: editing.map(|editing| EditPaint {
                                caret: editing.line.caret(),
                                marked: editing.line.marked(),
                                refused: editing.error.is_some(),
                            }),
                            bounds: at(*x, *y, width, *height),
                            text,
                            line,
                            key,
                            // A group row's key, in the first view
                            // column, reads from the left.
                            right: numeric[position]
                                && (!*group || *column > 0)
                                && editing.is_none(),
                            band: layer,
                            header: false,
                            opaque: *row_pinned || *column_pinned,
                            within: clip(*column_pinned, *row_pinned),
                            selected: !*group && selection.contains(cell),
                            tint: u8::from(*group && self.tint.group == Some(*row)),
                            // A group row shows focus on its whole row.
                            active: match *group {
                                true => position == 0 && selection.active.row == *row,
                                false => selection.active == cell,
                            },
                        });
                    }
                }
            }
            // One line under each row, kept out from under pinned rows.
            let hairline = f32::from(HAIRLINE);
            let (lead_end, tail_start) = (top, bottom);
            let across = right_edge.min(viewport.width);
            rules.push(at(0.0, layout.header - hairline, across, hairline));
            // A line along each pinned band's inner edge, where the rest
            // scrolls under it.
            let down = viewport.height.min(layout.header + layout.rows.total() as f32);
            if !column_bands[0].indices.is_empty() {
                rules.push(at(left - hairline, 0.0, hairline, down));
            }
            if !column_bands[2].indices.is_empty() {
                rules.push(at(right, 0.0, hairline, down));
            }
            if !row_bands[2].indices.is_empty() {
                rules.push(at(0.0, bottom - hairline, across, hairline));
            }
            for (_, y, height, pinned) in &rows {
                let line = y + height - hairline;
                if *pinned || (line >= lead_end && line < tail_start) {
                    rules.push(at(0.0, line, across, hairline));
                }
            }
            // Titles: those of scrolling columns first, then pinned ones
            // over them.
            let titles = layout.header - row_height;
            let mut spans = Vec::new();
            for pinned in [false, true] {
                for (column, x, width, _) in columns.iter().filter(|slot| slot.3 == pinned) {
                    let tint = match self.tint.header {
                        Some(held) if held == *column => 1 + u8::from(self.tint.pressed),
                        _ => 0,
                    };
                    let (text, right) = (state.header_text(*column), state.is_numeric(*column));
                    let bounds = at(*x, titles, *width, row_height);
                    cells.push(Painted::header(
                        bounds,
                        text,
                        right,
                        pinned,
                        clip(pinned, true),
                        tint,
                    ));
                }
                // The groups of columns above the titles, one run per
                // stretch of columns a group holds in view.
                for (level, run) in crate::header_groups::runs(state, &columns, pinned) {
                    let bounds = at(run.x, level as f32 * row_height, run.width, row_height);
                    spans.push((level, run.title.clone(), bounds));
                    let within = clip(pinned, true);
                    cells.push(Painted::header(bounds, run.title, false, pinned, within, 0));
                }
            }
            (cells, layout, viewport, page, spans)
        });
        crate::detail::follow(&self.state, &self.view, cx);
        let body = Bounds::new(
            bounds.origin + point(px(0.), px(layout.header)),
            size(bounds.size.width, (bounds.size.height - px(layout.header)).max(px(0.))),
        );
        self.scroll.record(body, &layout, &viewport);
        frame.painted = cells.len();
        frame.spans = spans;
        frame.outline =
            cells.iter().find(|cell| cell.active && cell.editing.is_none()).map(|cell| cell.bounds);
        frame.checks = boxes;
        frame.rules = rules;
        frame.page = page;
        frame.origin = bounds.origin;
        frame.bounds = bounds;
        frame.nodes.clear();
        if window.is_a11y_active() || frame.describe {
            frame.nodes = self
                .state
                .update(cx, |state, _| state.accessible_nodes(&layout, &viewport, bounds.origin));
            frame.counts =
                self.state.update(cx, |state, _| (state.row_count(), state.column_count()));
        }
        frame.scale = window.scale_factor();
        frame.layout = Some(layout);
        frame.viewport = Some(viewport);
        frame.row_height = row_height;
        (cells, window.insert_hitbox(bounds, HitboxBehavior::Normal))
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        (cells, hitbox): &mut (Vec<Painted>, Hitbox),
        window: &mut Window,
        cx: &mut App,
    ) {
        window.set_cursor_style(self.cursor, hitbox);
        let colors = self.colors;
        let style = window.text_style();
        let font_size = style.font_size.to_pixels(window.rem_size());
        let line_height = window.line_height();
        let padding = window.rem_size() * PADDING_REMS;
        let brush = Brush { colors, font: style.font(), font_size, line_height, padding };
        // A drag of a column edge follows the pointer wherever it goes,
        // so the view hears every move and release in the window.
        let view = self.view.clone();
        window.on_mouse_event(move |event: &MouseMoveEvent, phase, window, cx| {
            if phase == DispatchPhase::Bubble {
                view.update(cx, |view, cx| view.mouse_move(event, window, cx));
            }
        });
        let view = self.view.clone();
        window.on_mouse_event(move |_: &MouseUpEvent, phase, _, cx| {
            if phase == DispatchPhase::Bubble {
                view.update(cx, |view, cx| view.mouse_up(cx));
            }
        });
        let mut frame = self.frame.borrow_mut();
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
            for band in cells.chunk_by(|one, next| one.band == next.band) {
                paint_band(band, &mut frame.lines, &brush, bounds, window);
            }
            frame.lines.end_frame();
            if frame.lines.deferred() > 0 {
                // Some text is still to be shaped: draw again.
                window.request_animation_frame();
            }
            for rule in &frame.rules {
                window.paint_quad(fill(*rule, colors.border));
            }
            // The active cell's outline goes over the rules around it.
            let focused = self.focus.is_focused(window);
            for cell in cells.iter().filter(|cell| cell.active && cell.editing.is_none()) {
                let color = if focused { colors.caret } else { colors.muted };
                let clear = ui::transparent_black();
                let outline = quad(cell.bounds, px(0.), clear, CARET, color, Default::default());
                let mask = Some(ContentMask { bounds: cell.within.intersect(&bounds) });
                window.with_content_mask(mask, |window| window.paint_quad(outline));
            }
            let handler = ui::ElementInputHandler::new(bounds, self.view.clone());
            window.handle_input(&self.focus, handler, cx);
        });
    }
}
