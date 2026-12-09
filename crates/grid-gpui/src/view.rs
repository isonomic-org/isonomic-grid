// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::ops::Range;

use grid_core::Direction;
use grid_interact::{LineEdit, Move};
use grid_layout::Hit;
use ui::base::Scrollbar;
use ui::base::input::InputState;
use ui::component::menu::ContextMenuExt as _;
use ui::component::{ActiveTheme as _, press_fills};
use ui::prelude::FluentBuilder as _;
use ui::{
    App, Bounds, Context, Entity, FocusHandle, Focusable, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, Pixels, Point, Render, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, point, px, size,
};

use crate::actions::*;
use crate::element::{Colors, GridElement, SharedFrame};
use crate::pointer::Drag;
use crate::scroll::GridScrollHandle;
use crate::state::GridState;

/// Draws a [`GridState`] and routes input to it.
pub struct GridView {
    pub(crate) state: Entity<GridState>,
    pub(crate) focus: FocusHandle,
    pub(crate) frame: SharedFrame,
    pub(crate) drag: Option<Drag>,
    /// Whether a drag held past an edge scrolled on the last step, and
    /// so should take another when the grid is next drawn.
    pub(crate) autoscroll: bool,
    /// The column last pressed with the secondary button, for the menu.
    pub(crate) menu_column: Option<usize>,
    /// The search bar's field, made the first time the bar opens, and
    /// whether the bar is open.
    pub(crate) search_input: Option<Entity<InputState>>,
    pub(crate) searching: bool,
    /// The find bar, made the first time it opens.
    pub(crate) find: Option<crate::find_bar::FindBar>,
    /// The open filter menu and filter builder.
    pub(crate) filter_menu: Option<crate::filter_menu::FilterMenu>,
    pub(crate) builder: Option<crate::builder::Builder>,
    /// What the status bar last showed.
    pub(crate) status: Option<crate::status_bar::StatusMemo>,
    /// Whether the pointer is over a column edge it could drag, and
    /// what else it rests on.
    pub(crate) over_edge: bool,
    pub(crate) hovered: Hit,
    pub(crate) over_group: bool,
    /// Whether the last render had the strip of bars above the header.
    strip: bool,
    /// Bring the active cell into view in the next frame, with that
    /// frame's layout: a find's match may lie past the rows the last
    /// frame laid out.
    pub(crate) reveal_active: bool,
    /// What assistive technology calls the grid.
    accessible_name: ui::SharedString,
    /// Opens the cell and column menu from the keyboard.
    pub(crate) menu_handle: ui::component::menu::ContextMenuHandle,
    /// Closes that menu when the grid takes focus back.
    pub(crate) menu_focus: Option<Subscription>,
    /// Draws the rows' detail bands.
    pub(crate) detail: Option<crate::detail::DetailFn>,
    scroll: GridScrollHandle,
    _observe: Subscription,
    _events: Subscription,
}

impl GridView {
    /// A view that draws a grid's state and takes its input. Call
    /// [`crate::init`] once first, so its keys are bound.
    pub fn new(state: Entity<GridState>, cx: &mut Context<Self>) -> Self {
        let observe = cx.observe(&state, |_, _, cx| cx.notify());
        // A drag that points at a row follows it when the rows change.
        let events = cx.subscribe(&state, |this, _, event: &crate::GridEvent, cx| {
            if *event == crate::GridEvent::Changed {
                this.follow_fill(cx);
            }
        });
        Self {
            state,
            focus: cx.focus_handle(),
            frame: SharedFrame::default(),
            drag: None,
            autoscroll: false,
            menu_column: None,
            search_input: None,
            searching: false,
            find: None,
            status: None,
            filter_menu: None,
            builder: None,
            over_edge: false,
            hovered: Hit::Outside,
            over_group: false,
            strip: false,
            reveal_active: false,
            accessible_name: "Table".into(),
            menu_handle: ui::component::menu::ContextMenuHandle::new(),
            menu_focus: None,
            detail: None,
            scroll: GridScrollHandle::default(),
            _observe: observe,
            _events: events,
        }
    }

    /// The state it draws.
    pub fn state(&self) -> &Entity<GridState> {
        &self.state
    }

    /// Where the cells were last drawn in the window, header included:
    /// the view less its status bar and any open search or find bar.
    pub fn bounds(&self) -> Bounds<Pixels> {
        self.frame.borrow().bounds
    }

    /// How many cells the last frame painted, header included.
    pub fn painted_cells(&self) -> usize {
        self.frame.borrow().painted
    }

    /// The text a data cell was last painted with, while its line is
    /// still kept: what is on the screen, which is the cell's text only
    /// if nothing stale was drawn.
    pub fn drawn_text(&self, row: usize, column: usize, cx: &mut Context<Self>) -> Option<String> {
        let key = self
            .state
            .update(cx, |state, _| Some((state.row_id(row)?, *state.columns.get(column)?)))?;
        self.frame.borrow().lines.drawn(key).map(str::to_owned)
    }

    /// Whether the last frame drew a data cell as a yes-or-no box, and
    /// if so whether it was checked. `None` for a cell not drawn, or
    /// not drawn as a box.
    pub fn drawn_check(&self, row: usize, column: usize) -> Option<bool> {
        let frame = self.frame.borrow();
        let at = grid_interact::Cell { row, column };
        frame.checks.iter().find(|(cell, _)| *cell == at).map(|(_, checked)| *checked)
    }

    /// Whether the active cell was drawn whole among the cells, in the
    /// last frame.
    fn active_shown(&self, cx: &mut Context<Self>) -> bool {
        let active = self.state.read(cx).selection().active;
        let (Some(cell), Some(area)) =
            (self.cell_bounds(active.row, active.column), self.cell_area())
        else {
            return false;
        };
        cell.top() >= area.top() && cell.bottom() <= area.bottom()
    }

    /// How many cell texts were served from the shaped-line cache, and
    /// how many had to be shaped, since the last call.
    pub fn take_line_counts(&self) -> (usize, usize) {
        self.frame.borrow_mut().lines.take_counts()
    }

    /// The most cell texts any one frame shaped since the last call.
    pub fn take_line_peak(&self) -> usize {
        self.frame.borrow_mut().lines.take_peak()
    }

    /// How many cells the last frame left empty for a later frame to
    /// shape and draw.
    pub fn deferred_lines(&self) -> usize {
        self.frame.borrow().lines.deferred()
    }

    /// Names the grid for assistive technology, as a screen reader says
    /// it when the grid takes focus: "Table" unless named.
    pub fn set_accessible_name(&mut self, name: impl Into<ui::SharedString>) {
        self.accessible_name = name.into();
    }

    /// Keeps, from the next frame, what the grid gives assistive
    /// technology of the titles and cells in view, whether or not one
    /// is connected, for [`accessible_nodes`](Self::accessible_nodes):
    /// for a host's own checks and tests.
    pub fn describe_for_assistive_technology(&mut self, keep: bool, cx: &mut Context<Self>) {
        self.frame.borrow_mut().describe = keep;
        cx.notify();
    }

    /// What the last frame gave assistive technology of the titles and
    /// cells in view: titles first, then each row in view, left to
    /// right. Empty when none is connected and
    /// [`describe_for_assistive_technology`](Self::describe_for_assistive_technology)
    /// is off.
    pub fn accessible_nodes(&self) -> Vec<crate::AccessibleNode> {
        self.frame.borrow().nodes.clone()
    }

    /// Where the last frame drew the active cell's outline, which shows
    /// where the keyboard is: the cell, or a group row's whole row.
    /// `None` while a cell is being edited or the active cell is out of
    /// view.
    pub fn focus_outline(&self) -> Option<Bounds<Pixels>> {
        self.frame.borrow().outline
    }

    /// The spans of column groups the last frame drew above the
    /// titles: level, title and where.
    pub fn drawn_column_groups(&self) -> Vec<(usize, String, Bounds<Pixels>)> {
        self.frame.borrow().spans.clone()
    }

    /// The rows in the scrolling band of the last frame.
    pub fn visible_rows(&self) -> Range<usize> {
        let frame = self.frame.borrow();
        match (&frame.layout, &frame.viewport) {
            (Some(layout), Some(viewport)) => layout.visible_rows(viewport)[1].indices.clone(),
            _ => 0..0,
        }
    }

    /// Where a cell was laid out in the last frame, in the window.
    pub fn cell_bounds(&self, row: usize, column: usize) -> Option<Bounds<Pixels>> {
        self.cell_bounds_in(&self.frame.borrow(), row, column)
    }

    /// A point inside a column's header cell.
    pub fn header_point(&self, column: usize) -> Option<Point<Pixels>> {
        let frame = self.frame.borrow();
        let layout = frame.layout.as_ref()?;
        let first = self.cell_bounds_in(&frame, 0, column).map(|bounds| bounds.origin.x);
        let x = first.unwrap_or(frame.origin.x);
        Some(point(
            x + px(layout.columns.size(column) / 2.0),
            // The middle of the titles' row, under any column groups.
            frame.origin.y + px(layout.header - layout.rows.size(0).min(layout.header) / 2.0),
        ))
    }

    fn cell_bounds_in(
        &self,
        frame: &crate::element::Frame,
        row: usize,
        column: usize,
    ) -> Option<Bounds<Pixels>> {
        let layout = frame.layout.as_ref()?;
        let mut rect = layout.cell_rect(frame.viewport.as_ref()?, row, column)?;
        // A row taller by its detail band keeps its cells' height.
        if frame.row_height > 0.0 {
            rect.height = rect.height.min(frame.row_height);
        }
        Some(Bounds::new(
            frame.origin + point(px(rect.x), px(rect.y)),
            size(px(rect.width), px(rect.height)),
        ))
    }

    pub(crate) fn hit(&self, at: Point<Pixels>) -> Hit {
        let frame = self.frame.borrow();
        match (&frame.layout, &frame.viewport) {
            (Some(layout), Some(viewport)) => {
                let local = at - frame.origin;
                layout.hit(viewport, f32::from(local.x), f32::from(local.y))
            }
            _ => Hit::Outside,
        }
    }

    /// A point on a column's right edge in the header.
    pub fn header_edge(&self, column: usize) -> Option<Point<Pixels>> {
        let frame = self.frame.borrow();
        let width = frame.layout.as_ref()?.columns.size(column);
        drop(frame);
        Some(self.header_point(column)? + point(px(width / 2.0), px(0.)))
    }

    /// Moves the selection and scrolls it into view.
    pub(crate) fn go(&mut self, step: Move, extend: bool, cx: &mut Context<Self>) {
        if self.editor_key(step, extend, cx) {
            return;
        }
        // In an edit begun from the cell's own text, the keys that
        // move along a row move the caret along the line instead.
        let amending = self.state.read(cx).editing().is_some_and(|editing| editing.amend);
        let along: Option<fn(&mut LineEdit)> = match step {
            Move::Left => Some(LineEdit::move_left),
            Move::Right => Some(LineEdit::move_right),
            Move::Home => Some(LineEdit::move_to_start),
            Move::End => Some(LineEdit::move_to_end),
            _ => None,
        };
        if let (true, false, Some(along)) = (amending, extend, along) {
            return self.state.update(cx, |state, cx| state.edit_line(along, cx));
        }
        // Moving away from a cell being edited commits it first.
        if !self.state.update(cx, |state, cx| state.commit_edit(cx)) {
            return;
        }
        let page = self.frame.borrow().page.max(1);
        let to = self.state.update(cx, |state, cx| state.navigate(step, extend, page, cx));
        self.reveal(to, cx);
    }

    /// Scrolls a cell into view.
    pub(crate) fn reveal(&mut self, to: grid_interact::Cell, cx: &mut Context<Self>) {
        let reveal = {
            let frame = self.frame.borrow();
            match (&frame.layout, &frame.viewport) {
                (Some(layout), Some(viewport)) => {
                    let cell = frame.row_height.max(1.0);
                    Some(layout.reveal_cell(viewport, (to.row, to.column), cell))
                }
                _ => None,
            }
        };
        if let Some((x, y)) = reveal {
            self.state.update(cx, |state, cx| state.scroll_to(x, y, cx));
        }
    }
}

impl Focusable for GridView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for GridView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.watch_menu_focus(window, cx);
        if std::mem::take(&mut self.autoscroll) {
            self.drag_step(cx);
            if self.autoscroll {
                window.request_animation_frame();
            }
        }
        // Headers and group rows take the library's hover and press wash.
        let (hover, pressed) = press_fills(cx.theme().background, cx);
        let theme = cx.theme();
        let colors = Colors {
            background: theme.background,
            foreground: theme.foreground,
            muted: theme.muted_foreground,
            border: theme.border,
            selection: theme.selection,
            caret: theme.caret,
            error: theme.danger,
            hover,
            pressed,
            flash: theme.accent,
            pending: theme.muted,
        };
        let element = GridElement {
            view: cx.entity(),
            focus: self.focus.clone(),
            state: self.state.clone(),
            frame: self.frame.clone(),
            scroll: self.scroll.clone(),
            cursor: self.pointer_cursor(cx),
            tint: self.tint(),
            colors,
            reveal: false,
        };
        // The bars sit beside the cells, not inside them, so that keys
        // typed in them are not also the grid's. An open bar takes a
        // strip above the header and the cells start below it, so it
        // never covers a cell. When the strip appears, an active cell
        // that was in view is kept in view.
        let (search, find) = (self.search_bar(cx), self.find_bar(cx));
        let strip = search.is_some() || find.is_some();
        let appeared = strip && !std::mem::replace(&mut self.strip, strip);
        let reveal = (appeared && self.active_shown(cx)) || std::mem::take(&mut self.reveal_active);
        let element = GridElement { reveal, ..element };
        let header = px(self.frame.borrow().layout.as_ref().map_or(0.0, |layout| layout.header));
        let view = cx.entity();
        let bar = Scrollbar::track_width(cx);
        // The focused node is the grid's frame: named, and saying the
        // active cell as its value, so that moving reads it out.
        let active = (window.is_a11y_active() || self.frame.borrow().describe)
            .then(|| self.state.update(cx, |state, _| crate::a11y::active_text(state)));
        let grid = div()
            .id(("isonomic-grid", cx.entity_id()))
            .role(ui::a11y::Role::Group)
            .aria_label(self.accessible_name.clone())
            .when_some(active, |grid, active| grid.aria_value(active))
            .on_hover(cx.listener(|this, over: &bool, _, cx| {
                if !*over {
                    this.leave(cx);
                }
            }))
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .relative()
            .size_full();
        let grid = self
            .cell_actions(self.move_actions(grid, cx), cx)
            .on_mouse_down(MouseButton::Left, cx.listener(Self::mouse_down))
            .on_mouse_down(MouseButton::Right, cx.listener(Self::secondary_press))
            .on_action(cx.listener(|this, _: &Search, window, cx| this.open_search(window, cx)))
            .on_action(cx.listener(|this, _: &Find, window, cx| this.open_find(window, cx)))
            .on_action(cx.listener(|this, _: &FindNext, _, cx| this.find_move(false, cx)))
            .on_action(cx.listener(|this, _: &FindPrevious, _, cx| this.find_move(true, cx)))
            .on_action(cx.listener(|this, _: &SortAscending, _, cx| {
                this.sort_column(Some(Direction::Ascending), cx)
            }))
            .on_action(cx.listener(|this, _: &SortDescending, _, cx| {
                this.sort_column(Some(Direction::Descending), cx)
            }))
            .on_action(cx.listener(|this, _: &ClearSort, _, cx| this.sort_column(None, cx)))
            .on_action(cx.listener(|this, _: &PinThroughColumn, _, cx| this.pin_through_column(cx)))
            .on_action(cx.listener(|this, _: &UnpinColumns, _, cx| this.unpin_columns(cx)))
            .on_action(cx.listener(|this, _: &HideColumn, _, cx| this.hide_menu_column(cx)))
            .on_action(cx.listener(|this, _: &ShowAllColumns, _, cx| this.show_all_columns(cx)))
            .on_action(cx.listener(|this, _: &FitColumn, window, cx| {
                let column = this.menu_target(cx);
                this.fit_column(column, window, cx)
            }))
            .on_scroll(cx.listener(Self::scroll));
        let bands = self.detail_bands(f32::from(header), window, cx);
        let grid = grid
            .child(element)
            .children(bands)
            .child(
                div()
                    .absolute()
                    .top(header)
                    .right_0()
                    .bottom_0()
                    .w(bar)
                    .child(Scrollbar::vertical(&self.scroll).viewport_from_layout()),
            )
            .child(
                div()
                    .absolute()
                    .left_0()
                    .right_0()
                    .bottom_0()
                    .h(bar)
                    .child(Scrollbar::horizontal(&self.scroll).viewport_from_layout()),
            )
            .context_menu(move |menu, window, cx| GridView::build_menu(&view, menu, window, cx))
            .handle(&self.menu_handle);
        let bars = strip.then(|| {
            let theme = cx.theme();
            div()
                .debug_selector(|| "grid-bars".into())
                .flex()
                .flex_none()
                .justify_end()
                .items_center()
                .gap_2()
                .px_2()
                .py_1()
                .border_b_1()
                .border_color(theme.border)
                .bg(theme.background)
                .children(search)
                .children(find)
        });
        let body = self
            .row_actions(self.menu_actions(self.filter_actions(div(), cx), cx), cx)
            .relative()
            .flex_1()
            .min_h_0()
            .child(grid)
            .children(self.filter_menu_panel(window, cx))
            .children(self.builder_panel(window, cx))
            .children(self.editor_panel(cx))
            .children(self.fill_preview(cx))
            .children(self.fill_handle(cx))
            .children(self.row_drop(cx))
            .children(self.row_handle(cx));
        div().flex().flex_col().size_full().children(bars).child(body).child(self.status_bar(cx))
    }
}
