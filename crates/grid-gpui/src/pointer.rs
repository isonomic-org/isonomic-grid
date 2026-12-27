// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the pointer does in a grid: select, drag out a range, sort,
//! open groups, drag a column edge, and scroll.

use grid_interact::Cell;
use grid_layout::Hit;
use ui::{
    App, Context, CursorStyle, MouseButton, MouseDownEvent, MouseMoveEvent, Pixels, Point,
    ScrollEvent, Window, point, px,
};

pub(crate) use crate::drag_held::HeldAt;
use crate::element::Tint;
use crate::view::GridView;

/// How close to a column's right edge, in rems, a press in the header
/// takes hold of the edge instead of sorting.
const GRIP_REMS: f32 = 0.3125;

/// How far the pointer travels on a header, in rems, before a press
/// becomes a drag that moves the column.
const DRAG_SLACK_REMS: f32 = 0.5;

/// What the pressed pointer is doing.
pub(crate) enum Drag {
    /// Dragging a column's edge.
    Resize {
        column: usize,
        from: Pixels,
        /// The column's width when the drag began, in rems.
        width: f32,
    },
    /// Dragging out a range of cells; the pointer was last here.
    Select { at: Point<Pixels> },
    /// Pressed on a column's header: a click sorts by it, a drag moves
    /// it. `moved` is set once the pointer has gone far enough to be a
    /// drag; `add` when Shift was held, so the click adds a sort key.
    Column { column: usize, from: Pixels, moved: bool, add: bool },
    /// Dragging the fill handle; the cell under the pointer, if any,
    /// and its row's ID, by which it is found again when the rows
    /// change under the drag (see [`GridView::follow_fill`]).
    Fill { to: Option<Cell>, row: Option<grid_core::RowId> },
    /// Dragging the selected rows by their handle; the pointer was
    /// last at `at`, over the view row `over.0`, in its lower half if
    /// `over.1`: the rows would go just below it, or else just above.
    /// `None` is nowhere they would move to.
    Rows { at: Point<Pixels>, over: Option<(usize, bool)> },
    /// Dragging down the row numbers, selecting a run of rows; held
    /// past the top or bottom, it scrolls.
    Numbers { at: Point<Pixels> },
    /// Dragging a row's bottom edge, at view row `row`, from `from`;
    /// the row was `height` pixels tall, and `held` puts back what the
    /// drag changes.
    RowHeight { row: usize, from: Pixels, height: f32, held: crate::row_resize::HeldHeights },
}

impl GridView {
    /// The column whose right edge is within reach of a point in the
    /// header.
    fn edge_at(&self, at: Point<Pixels>, window: &Window) -> Option<usize> {
        let grip = window.rem_size() * GRIP_REMS;
        let Hit::Header { column } = self.hit(at - point(grip, px(0.))) else { return None };
        match self.hit(at + point(grip, px(0.))) {
            Hit::Header { column: next } if next == column => None,
            _ => Some(column),
        }
    }

    pub(crate) fn mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if event.pressed_button != Some(MouseButton::Left) {
            self.drag = None;
        }
        match self.drag {
            None => {
                // Nothing is being dragged: show whether an edge could be,
                // and what else is under the pointer.
                let over = self.edge_at(event.position, window).is_some();
                let hovered = self.hit(event.position);
                let group = match hovered {
                    Hit::Cell { row, .. } => self.state.update(cx, |state, _| state.is_group(row)),
                    _ => false,
                };
                let check = self.gutter_at(event.position);
                let edge = self.row_edge_at(event.position, window);
                let number = self.number_at(event.position).filter(|_| edge.is_none());
                if check != self.over_check
                    || number != self.over_number
                    || edge != self.over_row_edge
                {
                    self.over_row_edge = edge;
                    self.over_check = check;
                    self.over_number = number;
                    cx.notify();
                }
                if over != self.over_edge || hovered != self.hovered || group != self.over_group {
                    self.over_edge = over;
                    self.hovered = hovered;
                    self.over_group = group;
                    cx.notify();
                }
                self.follow_tip(window, cx);
                self.follow_part(event, window, cx);
            }
            Some(Drag::Resize { column, from, width }) => {
                let rem = f32::from(window.rem_size());
                let rems = width + f32::from(event.position.x - from) / rem;
                self.state.update(cx, |state, cx| state.set_width(column, rems, cx));
            }
            Some(Drag::Select { .. }) => {
                self.drag = Some(Drag::Select { at: event.position });
                self.drag_select(cx);
            }
            Some(Drag::Fill { .. }) => self.fill_drag(event.position, cx),
            Some(Drag::Numbers { .. }) => self.number_drag(event.position, cx),
            Some(Drag::RowHeight { .. }) => self.row_edge_drag(event.position, window, cx),
            Some(Drag::Rows { over, .. }) => {
                self.drag = Some(Drag::Rows { at: event.position, over });
                self.row_drag(cx);
            }
            Some(Drag::Column { column, from, moved, add }) => {
                let slack = window.rem_size() * DRAG_SLACK_REMS;
                let moved = moved || (event.position.x - from).abs() > slack;
                // The column goes where the pointer is, as it moves.
                let over = match self.hit(point(event.position.x, self.frame.borrow().origin.y)) {
                    Hit::Header { column: over } if moved => over,
                    _ => column,
                };
                self.state.update(cx, |state, cx| state.move_column(column, over, cx));
                self.drag = Some(Drag::Column { column: over, from, moved, add });
            }
        }
    }

    /// The pointer left the grid: nothing in it is hovered.
    pub(crate) fn leave(&mut self, window: &Window, cx: &mut Context<Self>) {
        if self.drag.is_none() && (self.over_check.take(), self.over_number.take()) != (None, None)
        {
            cx.notify();
        }
        if self.over_part.take().is_some()
            | self.over_link.take().is_some()
            | self.over_star.take().is_some()
            | self.over_row_edge.take().is_some()
        {
            cx.notify();
        }
        // A key ends the hover too, with the pointer still inside: the
        // tooltip that key asked for (`DescribeCell`) stays.
        if !window.last_input_was_keyboard() {
            self.hide_tip(cx);
        }
        if self.drag.is_none() && (self.over_edge || self.hovered != Hit::Outside) {
            self.over_edge = false;
            self.over_group = false;
            self.hovered = Hit::Outside;
            cx.notify();
        }
    }

    /// The cursor over the grid. A column edge resizes, a held column
    /// moves with the closed hand, a header sorts and a group row opens
    /// with the pointing hand, a cell being edited takes text, and any
    /// other cell selects with the arrow.
    pub fn pointer_cursor(&self, cx: &App) -> CursorStyle {
        match self.drag {
            Some(Drag::Resize { .. }) => return CursorStyle::ResizeColumn,
            Some(Drag::Column { moved: true, .. }) => return CursorStyle::ClosedHand,
            Some(Drag::Column { column, .. }) if self.state.read(cx).can_sort(column) => {
                return CursorStyle::PointingHand;
            }
            Some(Drag::Column { .. }) => return CursorStyle::Arrow,
            Some(Drag::Select { .. }) => return CursorStyle::Arrow,
            Some(Drag::Fill { .. }) => return CursorStyle::Crosshair,
            Some(Drag::Rows { .. }) => return CursorStyle::ClosedHand,
            Some(Drag::Numbers { .. }) => return CursorStyle::PointingHand,
            Some(Drag::RowHeight { .. }) => return CursorStyle::ResizeRow,
            None => {}
        }
        if self.over_row_edge.is_some() {
            return CursorStyle::ResizeRow;
        }
        if self.over_edge {
            return CursorStyle::ResizeColumn;
        }
        if self.over_check.flatten().is_some_and(|row| self.row_checkbox_disabled(row)) {
            return CursorStyle::OperationNotAllowed;
        }
        if let Some(cursor) = self.link_cursor() {
            return cursor;
        }
        if self.over_check.is_some()
            || self.over_number.is_some()
            || self.over_part.is_some()
            || self.over_star.is_some()
        {
            return CursorStyle::PointingHand;
        }
        match self.hovered {
            // A title that sorts takes the pointing hand; one that
            // cannot be sorted, the arrow.
            Hit::Header { column } if self.state.read(cx).can_sort(column) => {
                CursorStyle::PointingHand
            }
            Hit::Cell { .. } if self.over_group => CursorStyle::PointingHand,
            Hit::Cell { row, column }
                if self
                    .state
                    .read(cx)
                    .editing()
                    .is_some_and(|edit| edit.is_shown() && edit.cell == Cell { row, column }) =>
            {
                CursorStyle::IBeam
            }
            _ => CursorStyle::Arrow,
        }
    }

    /// What the header and group rows tint: the header under the pointer
    /// or held by it, and the group row under the pointer.
    pub(crate) fn tint(&self, cx: &App) -> Tint {
        if let Some(cell) = self.touched() {
            return Tint { touched: Some(cell), ..Tint::default() };
        }
        if let Some(Drag::Column { column, moved, .. }) = self.drag {
            // A held header reads pressed until it moves, if a click
            // sorts it; then it rides along with the pointer, tinted.
            let pressed = !moved && self.state.read(cx).can_sort(column);
            return Tint { header: Some(column), pressed, ..Tint::default() };
        }
        if let Some(Drag::Numbers { .. }) = self.drag {
            return Tint { number: self.over_number, number_held: true, ..Tint::default() };
        }
        if self.drag.is_some() || self.over_edge || self.on_row_edge() {
            return Tint::default();
        }
        if self.over_number.is_some() {
            return Tint { number: self.over_number, ..Tint::default() };
        }
        if self.over_check.is_some() {
            let held = self.held_check;
            return Tint { check: self.over_check, check_held: held, ..Tint::default() };
        }
        match self.hovered {
            Hit::Header { column } => Tint { header: Some(column), ..Tint::default() },
            Hit::Cell { row, .. } if self.over_group => {
                Tint { group: Some(row), ..Tint::default() }
            }
            _ => Tint {
                part: self.over_part,
                link: self.link_tint(),
                star: self.over_star,
                ..Tint::default()
            },
        }
    }

    pub(crate) fn mouse_up(&mut self, cx: &mut Context<Self>) {
        // A press on a header that never became a drag sorts by it;
        // with Shift held, it adds the column to the sort.
        if let Some(Drag::Column { column, moved: false, add, .. }) = self.drag {
            self.state.update(cx, |state, cx| match add {
                true => state.add_to_sort(column, cx),
                false => state.sort_by(column, cx),
            });
        }
        self.fill_release(cx);
        self.rows_release(cx);
        if std::mem::take(&mut self.held_check) {
            cx.notify();
        }
        self.drag = None;
        self.autoscroll = false;
    }

    pub(crate) fn mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus, cx);
        // A press, and any drag it starts, puts the tooltip away.
        self.hide_tip(cx);
        if !self.state.update(cx, |state, cx| state.commit_edit(cx)) {
            return;
        }
        let keys = (event.modifiers.shift, event.modifiers.secondary(cx));
        if self.row_edge_press(event.position, event.click_count, window, cx) {
            return;
        }
        if self.number_press(event.position, keys, cx) {
            return;
        }
        if self.gutter_press(event.position, event.modifiers.shift, cx) {
            return;
        }
        if let Some(column) = self.edge_at(event.position, window) {
            if event.click_count == 2 {
                return self.fit_column(column, window, cx);
            }
            let width = self.state.read(cx).widths().get(column).copied().unwrap_or_default();
            self.drag = Some(Drag::Resize { column, from: event.position.x, width });
            return;
        }
        let (extend, add) = (event.modifiers.shift, event.modifiers.secondary(cx));
        match self.hit(event.position) {
            Hit::Header { column } => {
                let add = event.modifiers.shift;
                self.drag =
                    Some(Drag::Column { column, from: event.position.x, moved: false, add });
            }
            Hit::Cell { row, column } => {
                if !extend && !add && self.on_detail_arrow(row, column, event.position, window, cx)
                {
                    self.state.update(cx, |state, cx| state.toggle_detail(row, cx));
                    return;
                }
                if !extend && !add && self.on_tree_arrow(row, column, event.position, window, cx) {
                    self.state.update(cx, |state, cx| state.toggle_group(row, cx));
                    return;
                }
                // A press with the command key on a link, or on its open
                // icon, opens it through the host; a plain press on its
                // text only selects.
                if !extend && !add && self.press_link_icon(row, column, cx) {
                    return;
                }
                if !extend && !add && self.press_star(row, column, cx) {
                    return;
                }
                if add && !extend && self.state.read(cx).is_link(column) {
                    self.state.update(cx, |state, cx| state.open_link(row, column, cx));
                    return;
                }
                let boxed =
                    !extend && !add && self.on_check_box(row, column, event.position, window);
                let group = self.state.update(cx, |state, cx| {
                    if state.is_group(row) {
                        state.toggle_group(row, cx);
                        return true;
                    }
                    state.click(Cell { row, column }, extend, add, cx);
                    // A press on a yes-or-no cell's box flips it; the
                    // second press of a double click leaves it be, so a
                    // double click is one flip and one step of undo.
                    if boxed && state.is_check(column) {
                        if event.click_count == 1 {
                            state.toggle_cell(cx);
                        }
                    } else if event.click_count == 2 && !extend && !add {
                        state.begin_edit(None, cx);
                    }
                    false
                });
                if !group && event.click_count == 1 {
                    self.drag = Some(Drag::Select { at: event.position });
                }
            }
            _ => {}
        }
    }

    pub(crate) fn scroll(
        &mut self,
        event: &ScrollEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.hide_tip(cx);
        let Some(delta) = self.scroll_delta(event, window) else { return };
        let limits = {
            let frame = self.frame.borrow();
            match (&frame.layout, &frame.viewport) {
                (Some(layout), Some(viewport)) => layout.max_scroll(viewport),
                _ => (0.0, 0.0),
            }
        };
        self.state.update(cx, |state, cx| {
            let x = (state.scroll.0 - f64::from(f32::from(delta.x))).clamp(0.0, limits.0);
            let y = (state.scroll.1 - f64::from(f32::from(delta.y))).clamp(0.0, limits.1);
            state.scroll_to(x, y, cx);
        });
    }
}
