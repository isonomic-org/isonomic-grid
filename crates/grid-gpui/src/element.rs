// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The one element that paints a grid. It asks the layout which rows
//! and columns are visible, reads just those cells, and paints them.

use grid_interact::{Cell, Mark};
use grid_layout::{Axis, Band, GridLayout, Viewport};
use ui::{
    App, Bounds, CursorStyle, Element, ElementId, Entity, GlobalElementId, Hitbox, HitboxBehavior,
    InspectorElementId, IntoElement, LayoutId, Pixels, Style, Window, point, px, relative, size,
};

use crate::state::GridState;

/// The line between rows.
pub(crate) const HAIRLINE: Pixels = px(1.);
/// The caret, and the rule under a cell being edited.
pub(crate) const CARET: Pixels = px(2.);
/// The most lines of text never seen before that one frame shapes.
/// The rest are left for the frames that follow.
pub(crate) const NEW_LINES_PER_FRAME: usize = 256;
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
    /// Which lines to draw between cells, and the host's borders.
    pub lines: crate::GridLines,
    pub borders: Option<crate::grid_lines::BorderFn>,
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
        // The column of row boxes, when shown, takes the left of the
        // grid; the cells are laid out in the rest.
        let full = bounds;
        let shown = self.state.read(cx).row_checkboxes();
        let gutter = crate::gutter::width(shown, window.line_height(), window.rem_size());
        let bounds = crate::gutter::cells(full, gutter);
        let mut marks = Vec::new();
        let at = |x: f32, y: f32, w: f32, h: f32| {
            Bounds::new(bounds.origin + point(px(x), px(y)), size(px(w), px(h)))
        };
        let moved = self.scroll.take_moved();
        let mut rules = Vec::new();
        let mut boxes = Vec::new();
        let mut washes = Vec::new();
        let (mut group_rules, mut bordered, mut border_lines) =
            (Vec::new(), Vec::new(), Vec::new());
        let scale = window.scale_factor();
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
                columns: Axis::variable(
                    (state.laid_widths(f32::from(bounds.size.width) / rem).iter())
                        .map(|rems| rems * rem)
                        .collect(),
                ),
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
            let checked: Vec<bool> = (ids.iter())
                .map(|id| id.is_some_and(|id| state.row_selection().contains(id)))
                .collect();
            if shown {
                marks = crate::gutter::lay_out(
                    state,
                    &rows,
                    &checked,
                    (top, bottom),
                    (full, gutter),
                    (layout.header - row_height, row_height),
                );
            }
            lines.use_data(state.shown_version());
            state.show_rows(row_bands[1].indices.clone());
            for layer in 0..=2 {
                for (((((row, y, height, row_pinned), group), id), figured), checked) in
                    rows.iter().zip(&groups).zip(&ids).zip(&figured).zip(&checked)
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
                                    _ => 0,
                                }
                            }
                            (_, None, _) if !*group && state.is_paged() => 4,
                            _ => 0,
                        };
                        let wash = match *group {
                            true => self.colors.group,
                            false => self.colors.stripe.filter(|_| row % 2 == 1),
                        };
                        if let Some(wash) = wash {
                            washes.push((cell, wash));
                        }
                        if self.borders.is_some() && !*group {
                            let within = clip(*column_pinned, *row_pinned);
                            bordered.push((*row, *column, at(*x, *y, width, *height), within));
                        }
                        cells.push(Painted {
                            wash,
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
                            selected: !*group && (*checked || selection.contains(cell)),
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
            let hairline = crate::grid_lines::hairline(scale);
            let (lead_end, tail_start) = (top, bottom);
            let across = right_edge.min(viewport.width);
            // Under a header of its own color, the line runs as far.
            let header_rule =
                if self.colors.header == self.colors.background { across } else { viewport.width };
            rules.push(at(0.0, layout.header - hairline, header_rule, hairline));
            // A line along each pinned band's inner edge, where the rest
            // scrolls under it.
            let down = viewport.height.min(layout.header + layout.rows.total() as f32);
            if !column_bands[0].indices.is_empty() || shown {
                rules.push(at(left - hairline, 0.0, hairline, down));
            }
            if !column_bands[2].indices.is_empty() {
                rules.push(at(right, 0.0, hairline, down));
            }
            if !row_bands[2].indices.is_empty() {
                rules.push(at(0.0, bottom - hairline, across, hairline));
            }
            for ((_, y, height, pinned), group) in rows.iter().zip(&groups) {
                let line = y + height - hairline;
                let shown = *pinned || (line >= lead_end && line < tail_start);
                // A group row has its line whatever the lines between rows.
                match (shown, *group) {
                    (true, true) => group_rules.push(at(0.0, line, across, hairline)),
                    (true, false) if self.lines.horizontal => {
                        rules.push(at(0.0, line, across, hairline))
                    }
                    _ => {}
                }
            }
            if self.lines.vertical {
                let lines = (hairline, down);
                rules.extend(crate::grid_lines::vertical(&columns, (left, right), lines, at));
            }
            if let Some(rule) = &self.borders {
                border_lines = crate::grid_lines::borders(state, rule, &bordered, px(hairline));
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
        frame.washes = washes;
        frame.rules = rules;
        frame.group_rules = group_rules;
        frame.borders = border_lines;
        frame.page = page;
        frame.origin = bounds.origin;
        frame.bounds = full;
        frame.gutter = marks;
        frame.nodes.clear();
        if window.is_a11y_active() || frame.describe {
            frame.nodes = self
                .state
                .update(cx, |state, _| state.accessible_nodes(&layout, &viewport, bounds.origin));
            let frame = &mut *frame;
            crate::gutter::describe(&mut frame.nodes, &frame.gutter);
            frame.counts =
                self.state.update(cx, |state, _| (state.row_count(), state.column_count()));
        }
        frame.scale = window.scale_factor();
        frame.layout = Some(layout);
        frame.viewport = Some(viewport);
        frame.row_height = row_height;
        (cells, window.insert_hitbox(full, HitboxBehavior::Normal))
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
        crate::element_paint::paint(self, bounds, cells, hitbox, window, cx);
    }
}
