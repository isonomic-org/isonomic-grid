// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_core::Direction;
use grid_interact::{LineEdit, Move};
use grid_layout::Hit;
use ui::base::Scrollbar;
use ui::base::input::InputState;
use ui::component::ActiveTheme as _;
use ui::component::menu::ContextMenuExt as _;
use ui::prelude::FluentBuilder as _;
use ui::{
    App, Bounds, Context, Entity, FocusHandle, Focusable, InteractiveElement as _, IntoElement,
    MouseButton, ParentElement as _, Pixels, Point, Render, StatefulInteractiveElement as _,
    Styled as _, Subscription, Window, div, px,
};

use crate::actions::*;
use crate::element::{GridElement, SharedFrame};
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
    /// The row box under the pointer: `Some(None)` for the header's.
    pub(crate) over_check: Option<Option<usize>>,
    /// Whether a row box is held by the pointer.
    pub(crate) held_check: bool,
    /// The row number under the pointer: `Some(None)` for the corner.
    pub(crate) over_number: Option<Option<usize>>,
    /// The row whose edge the pointer rests on, in the row numbers.
    pub(crate) over_row_edge: Option<usize>,
    /// The yes-or-no box or link text under the pointer, by cell.
    pub(crate) over_part: Option<grid_interact::Cell>,
    pub(crate) over_link: Option<(grid_interact::Cell, bool, bool)>,
    pub(crate) over_star: Option<(grid_interact::Cell, u32)>,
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
    pub(crate) live: crate::live_cells::Live,
    pub(crate) touch: crate::touch::Touch,
    /// The grid's own colors over the library's theme.
    pub(crate) theme: crate::GridTheme,
    /// What the body says with no rows.
    pub(crate) empty_text: crate::empty_state::EmptyText,
    /// The progress line over the body during background work.
    pub(crate) progress: crate::progress::ProgressLine,
    /// Whether the new-row line shows under the body.
    pub(crate) new_row_line: bool,
    /// The lines between cells, and the host's rule for borders.
    pub(crate) lines: crate::GridLines,
    pub(crate) borders: Option<crate::grid_lines::BorderFn>,
    /// Style rules that border cells.
    pub(crate) border_rules: crate::border_rules::BorderRules,
    /// The tooltip over a title or cell, waiting or shown, and whether
    /// cells whose text is cut have one.
    pub(crate) tip: Option<crate::header_tip::Tip>,
    pub(crate) cell_tips: bool,
    pub(crate) tip_rule: Option<crate::header_tip::TipFn>,
    /// The field over a title being renamed.
    pub(crate) rename: Option<crate::rename::Renaming>,
    /// The column panel, while open.
    pub(crate) tool_panel: Option<crate::tool_panel::ToolPanel>,
    pub(crate) filter_row: crate::filter_row::FilterRow,
    scroll: GridScrollHandle,
    _observe: Subscription,
    _events: Subscription,
    _keys: Subscription,
}

impl GridView {
    /// A view that draws a grid's state and takes its input. Call
    /// [`crate::init`] once first, so its keys are bound.
    ///
    /// ```
    /// use grid_core::{ColumnSpec, ColumnType, Table, Value};
    /// use grid_gpui::{GridState, GridView};
    /// use ui::{AppContext as _, TestAppContext};
    ///
    /// let mut cx = TestAppContext::single();
    /// cx.update(|cx| {
    ///     ui::init(cx);
    ///     grid_gpui::init(cx);
    /// });
    /// let mut table = Table::new(vec![ColumnSpec::new("name", "Name", ColumnType::Text)]);
    /// table.push(&[Value::text("Ada")]).unwrap();
    /// // A headless window here; an app opens its own.
    /// let (grid, cx) = cx.add_window_view(|_, cx| {
    ///     let state = cx.new(|cx| GridState::new(table, cx));
    ///     GridView::new(state, cx)
    /// });
    /// // Draw one frame, as a running window does, so the cells are laid out.
    /// cx.run_until_parked();
    /// cx.update(|window, cx| window.draw(cx).clear(cx));
    /// assert!(grid.read_with(cx, |grid, _| grid.cell_bounds(0, 0)).is_some());
    /// ```
    pub fn new(state: Entity<GridState>, cx: &mut Context<Self>) -> Self {
        let observe = cx.observe(&state, |_, _, cx| cx.notify());
        // A drag that points at a row follows it when the rows change.
        let events = cx.subscribe(&state, |this, _, event: &crate::GridEvent, cx| {
            if *event == crate::GridEvent::Changed {
                this.follow_fill(cx);
                // Never another row's text, or a value no longer held.
                this.hide_tip(cx);
            }
        });
        // Any key in the grid puts the tooltip away before the key's own
        // action, so a key that shows one (`DescribeCell`) still does.
        let focus = cx.focus_handle();
        let (this, inside) = (cx.weak_entity(), focus.clone());
        let keys = cx.intercept_keystrokes(move |_, window, cx| {
            if inside.contains_focused(window, cx) {
                let _ = this.update(cx, |this, cx| this.hide_tip(cx));
            }
        });
        Self {
            state,
            focus,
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
            over_check: None,
            held_check: false,
            over_part: None,
            over_link: None,
            over_star: None,
            over_number: None,
            over_row_edge: None,
            strip: false,
            reveal_active: false,
            accessible_name: "Table".into(),
            menu_handle: ui::component::menu::ContextMenuHandle::new(),
            menu_focus: None,
            detail: None,
            live: Default::default(),
            touch: Default::default(),
            theme: Default::default(),
            empty_text: Default::default(),
            progress: Default::default(),
            new_row_line: false,
            lines: Default::default(),
            borders: None,
            border_rules: Default::default(),
            tip: None,
            cell_tips: true,
            tip_rule: None,
            rename: None,
            tool_panel: None,
            filter_row: Default::default(),
            scroll: GridScrollHandle::default(),
            _observe: observe,
            _events: events,
            _keys: keys,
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

    pub(crate) fn hit(&self, at: Point<Pixels>) -> Hit {
        let frame = self.frame.borrow();
        match (&frame.layout, &frame.viewport) {
            (Some(layout), Some(viewport)) => {
                let local = at - frame.origin;
                frame.merges.hit(layout.hit(viewport, f32::from(local.x), f32::from(local.y)))
            }
            _ => Hit::Outside,
        }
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
        self.state.update(cx, |state, cx| {
            state.sync_bound(cx);
            state.apply_queued(cx)
        });
        self.fit_declared(window, cx);
        if std::mem::take(&mut self.autoscroll) {
            self.drag_step(cx);
            if self.autoscroll {
                window.request_animation_frame();
            }
        }
        let colors = self.colors(cx);
        let element = GridElement {
            view: cx.entity(),
            focus: self.focus.clone(),
            state: self.state.clone(),
            frame: self.frame.clone(),
            scroll: self.scroll.clone(),
            cursor: self.pointer_cursor(cx),
            tint: self.tint(cx),
            colors,
            reveal: false,
            lines: self.lines,
            borders: self.borders_now(cx),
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
            .then(|| self.state.update(cx, |state, _| crate::a11y_active::active_text(state)));
        let grid = div()
            .id(("isonomic-grid", cx.entity_id()))
            .role(ui::a11y::Role::Group)
            .aria_label(self.accessible_name.clone())
            .when_some(active, |grid, active| grid.aria_value(active))
            .on_hover(cx.listener(|this, over: &bool, window, cx| {
                if !*over {
                    this.leave(window, cx);
                }
            }))
            .key_context(CONTEXT)
            .track_focus(&self.focus)
            .relative()
            .size_full();
        let grid = self
            .column_actions(self.cell_actions(self.move_actions(grid, cx), cx), cx)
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
            .on_action(cx.listener(|this, _: &AddToSort, _, cx| this.sort_key(true, cx)))
            .on_action(cx.listener(|this, _: &RemoveFromSort, _, cx| this.sort_key(false, cx)))
            .on_action(
                cx.listener(|this, _: &DescribeColumn, window, cx| {
                    this.describe_column(window, cx)
                }),
            )
            .on_action(
                cx.listener(|this, _: &DescribeCell, window, cx| this.describe_cell(window, cx)),
            )
            .on_action(cx.listener(|this, _: &RenameColumn, window, cx| {
                let column = this.menu_target(cx);
                this.open_rename(column, window, cx)
            }))
            .map(|el| self.column_and_row_actions(el, cx))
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
            .children(self.filter_row_view(window, cx))
            .children(self.empty_body(cx))
            .children(self.load_banner(cx))
            .children(self.new_row_bar(true, cx))
            .children(self.progress_line(window, cx))
            .children(self.tip_panel(window, cx))
            .children(self.filter_menu_panel(window, cx))
            .children(self.builder_panel(window, cx))
            .children(self.editor_panel(cx))
            .children(self.rename_field(cx))
            .children(self.fill_preview(cx))
            .children(self.fill_handle(cx))
            .children(self.row_drop(cx))
            .children(self.row_edge_mark(cx))
            .children(self.group_toggles(cx))
            .children(self.live_widgets(window, cx))
            .children(self.row_handle(cx));
        div()
            .flex()
            .flex_col()
            .size_full()
            .children(bars)
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(body.min_w_0())
                    .children(self.tool_panel_view(window, cx)),
            )
            .children(self.new_row_bar(false, cx))
            .child(self.status_bar(cx))
    }
}
