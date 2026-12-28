// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Drawing the column panel beside the cells: a search field, select
//! all and clear all, the grouping area, and the list of columns, of
//! which only the rows in view are made.

use grid_core::ColumnId;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::checkbox::Checkbox;
use ui::component::input::Input;
use ui::component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _, StyledExt as _};
use ui::prelude::FluentBuilder as _;
use ui::{
    AnyElement, App, AppContext as _, ClickEvent, Context, DragMoveEvent, InteractiveElement as _,
    IntoElement, ParentElement as _, Render, StatefulInteractiveElement as _, Styled as _, Window,
    div, uniform_list,
};

use crate::actions::{
    Cancel, Confirm, MoveDown, MoveRowsDown, MoveRowsUp, MoveUp, PANEL_CONTEXT, PANEL_LIST_CONTEXT,
    ToggleColumnPanel, ToggleFilterPanel,
};
use crate::tool_panel::{PanelColumn, PanelTab, PinSide};
use crate::view::GridView;

/// A column picked up by its handle in the panel.
#[derive(Clone)]
pub(crate) struct PanelDrag {
    id: ColumnId,
    title: String,
}

impl Render for PanelDrag {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .px_2()
            .py_1()
            .rounded(theme.radius)
            .border_1()
            .border_color(theme.border)
            .bg(theme.popover)
            .text_color(theme.popover_foreground)
            .text_xs()
            .cursor_grabbing()
            .child(self.title.clone())
    }
}

/// A small quiet button, found in tests by its selector.
fn small(id: String, label: &'static str) -> Button {
    let selector = id.clone();
    Button::new(ui::ElementId::Name(id.into()))
        .debug_selector(move || selector)
        .xsmall()
        .ghost()
        .label(label)
}

impl GridView {
    fn panel_row(
        &self,
        index: usize,
        column: &PanelColumn,
        last: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let accent = theme.accent;
        let current = self.tool_panel.as_ref().and_then(|p| p.current.as_ref()) == Some(&column.id);
        let shown = column.shown_at.is_some();
        let id = column.id.clone();
        let check = {
            let id = id.clone();
            Checkbox::new(("panel-show", index))
                .debug_selector(move || format!("panel-show-{index}"))
                .label(column.title.clone())
                .tooltip(column.title.clone())
                .checked(shown)
                .disabled(shown && last)
                .on_click(
                    cx.listener(move |this, _: &bool, _, cx| this.panel_set_shown(&id, !shown, cx)),
                )
        };
        let drag = PanelDrag { id: id.clone(), title: column.title.clone() };
        let handle = div()
            .id(("panel-handle", index))
            .debug_selector(move || format!("panel-handle-{index}"))
            .px_1()
            .text_xs()
            .text_color(theme.muted_foreground)
            .when(shown, |handle| {
                handle
                    .cursor_grab()
                    .hover(|style| style.bg(theme.accent))
                    .on_drag(drag, |drag, _, _, cx| cx.new(|_| drag.clone()))
            })
            .child("⋮⋮");
        let pin = |side: PinSide, label: &'static str, which: &'static str| {
            let (id, to) = (id.clone(), if column.pinned == side { PinSide::None } else { side });
            let button =
                small(format!("panel-pin-{which}-{index}"), label).disabled(!shown).on_click(
                    cx.listener(move |this, _: &ClickEvent, _, cx| this.panel_pin(&id, to, cx)),
                );
            if column.pinned == side { button.primary() } else { button }
        };
        let (pin_left, pin_right) =
            (pin(PinSide::Leading, "L", "leading"), pin(PinSide::Trailing, "R", "trailing"));
        let group = {
            let (id, grouped) = (id.clone(), column.grouped);
            let button = small(format!("panel-group-{index}"), "Group").on_click(
                cx.listener(move |this, _: &ClickEvent, _, cx| this.panel_group(&id, !grouped, cx)),
            );
            if grouped { button.primary() } else { button }
        };
        let (target, pick) = (column.shown_at, id.clone());
        div()
            .id(("panel-row", index))
            .debug_selector(move || format!("panel-row-{index}"))
            .flex()
            .items_center()
            .gap_1()
            .px_1()
            .rounded(theme.radius)
            .when(current, |row| row.bg(theme.accent))
            .on_mouse_down(
                ui::MouseButton::Left,
                cx.listener(move |this, _, window, cx| this.panel_focus_row(&pick, window, cx)),
            )
            .drag_over::<PanelDrag>(move |style, _, _, _| style.bg(accent))
            .on_drop(cx.listener(move |this, drag: &PanelDrag, _, cx| {
                if let Some(to) = target {
                    this.panel_move(&drag.id, to, cx);
                }
            }))
            .child(handle)
            .child(div().flex_1().min_w_0().overflow_hidden().child(check))
            .child(pin_left)
            .child(pin_right)
            .child(group)
            .into_any_element()
    }

    /// The column tab's body: select all and clear all, the grouping
    /// area and the list.
    fn columns_body(&mut self, cx: &mut Context<Self>) -> ui::Div {
        let Some(panel) = self.tool_panel.as_ref() else { return div() };
        let (focus, scroll) = (panel.focus.clone(), panel.scroll.clone());
        let theme = cx.theme().clone();
        let accent = theme.accent;
        let listed = self.column_panel_listed(cx);
        let titles = self.column_panel_columns(cx);
        let shown = titles.iter().filter(|c| c.shown_at.is_some()).count();
        let grouped = self.state.read(cx).query().group_by.clone();
        let title = |id: &ColumnId| {
            titles.iter().find(|c| c.id == *id).map_or_else(String::new, |c| c.title.clone())
        };
        let chips = grouped.iter().enumerate().map(|(at, id)| {
            let remove = id.clone();
            Button::new(("panel-ungroup", at))
                .debug_selector(move || format!("panel-ungroup-{at}"))
                .xsmall()
                .outline()
                .label(title(id))
                .icon(IconName::Close)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.panel_group(&remove, false, cx)
                }))
        });
        let groups = div()
            .id("panel-groups")
            .debug_selector(|| "panel-groups".into())
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .p_1()
            .rounded(theme.radius)
            .border_1()
            .border_dashed()
            .border_color(theme.border)
            .text_xs()
            .text_color(theme.muted_foreground)
            .drag_over::<PanelDrag>(move |style, _, _, _| style.bg(accent))
            .on_drop(
                cx.listener(|this, drag: &PanelDrag, _, cx| this.panel_group(&drag.id, true, cx)),
            )
            .when(grouped.is_empty(), |area| area.child("Drag here to group"))
            .children(chips);
        let view = cx.entity();
        let rows = listed.clone();
        let list = uniform_list("panel-list", listed.len(), move |range, _, cx: &mut App| {
            view.update(cx, |this, cx| {
                range
                    .filter_map(|index| {
                        Some(this.panel_row(index, rows.get(index)?, shown <= 1, cx))
                    })
                    .collect::<Vec<_>>()
            })
        })
        .track_scroll(&scroll)
        .flex_1()
        .min_h_0();
        let all = small("panel-all".into(), "Select all").on_click(
            cx.listener(|this, _: &ClickEvent, _, cx| this.panel_set_all_shown(true, cx)),
        );
        let none = small("panel-none".into(), "Clear all").on_click(
            cx.listener(|this, _: &ClickEvent, _, cx| this.panel_set_all_shown(false, cx)),
        );
        let keys = div()
            .id("panel-keys")
            .debug_selector(|| "panel-keys".into())
            .key_context(PANEL_LIST_CONTEXT)
            .track_focus(&focus)
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .on_action(cx.listener(|this, _: &MoveUp, _, cx| this.panel_step(-1, cx)))
            .on_action(cx.listener(|this, _: &MoveDown, _, cx| this.panel_step(1, cx)))
            .on_action(cx.listener(|this, _: &MoveRowsUp, _, cx| this.panel_move_current(-1, cx)))
            .on_action(cx.listener(|this, _: &MoveRowsDown, _, cx| this.panel_move_current(1, cx)))
            .on_action(cx.listener(|this, _: &Confirm, _, cx| this.panel_toggle_current(cx)))
            .child(list);
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_2()
            .child(div().flex().gap_1().child(all).child(none))
            .child(groups)
            .child(keys)
    }

    /// The panel beside the cells, while it is open, with an edge that
    /// drags its width. Under a narrow window it lies over the cells
    /// instead of narrowing them.
    pub(crate) fn tool_panel_view(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let panel = self.tool_panel.as_ref()?;
        let (search, notice, tab, width) =
            (panel.search.clone(), panel.notice.clone(), panel.tab, panel.width);
        let theme = cx.theme().clone();
        let accent = theme.accent;
        let (name, selector) = match tab {
            PanelTab::Columns => ("Columns", "column-panel"),
            _ => ("Filters", "filter-panel"),
        };
        let body = match tab {
            PanelTab::Columns => self.columns_body(cx),
            _ => self.filters_body(window, cx),
        };
        let narrow = window.viewport_size().width < theme.semantic_tokens().spacing.xl * 24.;
        let edge = div()
            .id("panel-resize")
            .debug_selector(|| "panel-resize".into())
            .absolute()
            .top_0()
            .bottom_0()
            .left_0()
            .w_1()
            .cursor_col_resize()
            .hover(move |style| style.bg(accent))
            .on_drag(PanelResize, |_, _, _, cx| cx.new(|_| PanelResize));
        let panel = div()
            .id(selector)
            .debug_selector(move || selector.into())
            .role(ui::a11y::Role::Region)
            .aria_label(name)
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .map(|panel| match width {
                Some(width) => panel.w(width),
                None => panel.w_72(),
            })
            .h_full()
            .gap_2()
            .p_2()
            .border_l_1()
            .border_color(theme.border)
            .bg(theme.background)
            .text_sm()
            .occlude()
            .when(narrow, |panel| panel.absolute().top_0().right_0().bottom_0().shadow_lg())
            .key_context(PANEL_CONTEXT)
            .on_drag_move(cx.listener(|this, event: &DragMoveEvent<PanelResize>, window, cx| {
                this.panel_resize(event.bounds.right() - event.event.position.x, window, cx)
            }))
            .on_action(
                cx.listener(move |this, _: &Cancel, window, cx| this.toggle_panel(tab, window, cx)),
            )
            .on_action(cx.listener(|this, _: &ToggleColumnPanel, window, cx| {
                this.toggle_column_panel(window, cx)
            }))
            .on_action(cx.listener(|this, _: &ToggleFilterPanel, window, cx| {
                this.toggle_panel(PanelTab::Filters, window, cx)
            }))
            .child(edge)
            .child(div().font_semibold().child(name))
            .child(
                div()
                    .debug_selector(|| "panel-search".into())
                    .child(Input::new(&search).xsmall().aria_label("Search columns")),
            )
            .child(body)
            .children(notice.map(|notice| {
                div()
                    .id("panel-notice")
                    .debug_selector(|| "panel-notice".into())
                    .role(ui::a11y::Role::Status)
                    .aria_label(notice.clone())
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(notice)
            }));
        Some(panel.into_any_element())
    }
}

/// The panel's edge, held while its width is dragged.
#[derive(Clone, Copy)]
pub(crate) struct PanelResize;

impl Render for PanelResize {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}
