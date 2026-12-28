// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The side panel's filter tab: every column of the table with the
//! filter it has, those with one first, each opening the same filter
//! menu its title does, and a button that clears them all.

use grid_core::{ColumnId, Condition};
use grid_formats::condition_operands;
use ui::component::button::{Button, ButtonVariants as _};
use ui::component::{ActiveTheme as _, Disableable as _, IconName, Sizable as _};
use ui::{
    AnyElement, App, ClickEvent, Context, InteractiveElement as _, IntoElement, ParentElement as _,
    Pixels, StatefulInteractiveElement as _, Styled as _, Window, div, uniform_list,
};

use crate::filter_menu::{kind_label, preset_label};
use crate::view::GridView;

/// A column as the filter tab lists it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PanelFilter {
    /// The column.
    pub id: ColumnId,
    /// Its title.
    pub title: String,
    /// Its place among the shown columns, or `None` while hidden.
    pub shown_at: Option<usize>,
    /// The condition its menu has set, if any.
    pub condition: Option<Condition>,
    /// That condition in words: "Greater than 9", "2 chosen".
    pub summary: String,
}

impl PanelFilter {
    /// What assistive technology calls its section: the title, and
    /// whether it is filtered and hidden.
    pub fn label(&self) -> String {
        let mut label = self.title.clone();
        if self.condition.is_some() {
            label.push_str(", filtered");
        }
        if self.shown_at.is_none() {
            label.push_str(", hidden");
        }
        label
    }
}

pub(crate) fn summary(condition: &Condition, spec: &grid_core::ColumnSpec) -> String {
    match condition {
        Condition::InSet(values) => format!("{} chosen", values.len()),
        Condition::NotInSet(values) => format!("All but {}", values.len()),
        Condition::Within(preset) => preset_label(*preset),
        condition => {
            let (first, second) = condition_operands(condition, spec);
            let words = [kind_label(condition.kind()), first.as_str(), second.as_str()];
            words.iter().filter(|word| !word.is_empty()).copied().collect::<Vec<_>>().join(" ")
        }
    }
}

impl GridView {
    /// The filter tab's columns whose titles hold what the panel's
    /// search field holds: those with a filter first, each part in the
    /// panel's order. Empty while the panel is closed.
    pub fn filter_panel_columns(&self, cx: &App) -> Vec<PanelFilter> {
        let state = self.state.read(cx);
        let specs = state.table().specs();
        let (mut filtered, mut plain): (Vec<PanelFilter>, Vec<PanelFilter>) = self
            .column_panel_listed(cx)
            .into_iter()
            .map(|column| {
                let condition = state.column_filter(&column.id).cloned();
                let spec = specs.iter().find(|spec| spec.id == column.id);
                let summary = match (&condition, spec) {
                    (Some(condition), Some(spec)) => summary(condition, spec),
                    _ => String::new(),
                };
                PanelFilter {
                    id: column.id,
                    title: column.title,
                    shown_at: column.shown_at,
                    condition,
                    summary,
                }
            })
            .partition(|column| column.condition.is_some());
        filtered.append(&mut plain);
        filtered
    }

    /// Opens a shown column's filter menu from the panel, drawn in the
    /// panel's filter tab in place of the list, with the same controls
    /// as under its title. A hidden column's filter stays and applies,
    /// but has no menu to open.
    pub fn panel_open_filter(
        &mut self,
        id: &ColumnId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let at = self.state.read(cx).shown_columns().iter().position(|shown| shown == id);
        let Some(at) = at else { return };
        self.open_filter_menu(at, window, cx);
        let in_panel = self.tool_panel.is_some();
        if let Some(menu) = self.filter_menu.as_mut().filter(|_| in_panel) {
            menu.docked = true;
        }
        if let Some(panel) = &mut self.tool_panel {
            panel.menu_from = Some(id.clone());
        }
        cx.notify();
    }

    /// Whether the open filter menu is drawn in the side panel's filter
    /// tab rather than under its column's title.
    pub fn filter_menu_in_panel(&self) -> bool {
        self.filter_menu.as_ref().is_some_and(|menu| menu.docked)
    }

    /// Where the keyboard goes once a filter menu closes: back to the
    /// panel's button for the column, for a menu drawn in the panel
    /// while it is still open, else to the cells.
    pub(crate) fn focus_after_menu(
        &mut self,
        docked: Option<ColumnId>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match (docked, &mut self.tool_panel) {
            (Some(id), Some(panel)) => {
                panel.menu_from = Some(id);
                window.focus(&panel.menu_focus.clone(), cx);
            }
            _ => window.focus(&self.focus, cx),
        }
    }

    /// Clears one column's filter from the panel.
    pub fn panel_clear_filter(&mut self, id: &ColumnId, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| _ = state.try_column_filter(id, None, cx));
    }

    /// Sets the panel's width from a drag of its edge, kept between a
    /// narrow floor and what leaves the cells as much room.
    pub(crate) fn panel_resize(&mut self, width: Pixels, window: &Window, cx: &mut Context<Self>) {
        let floor = ui::rems(12.).to_pixels(window.rem_size());
        let ceiling = (window.viewport_size().width - floor).max(floor);
        if let Some(panel) = &mut self.tool_panel {
            panel.width = Some(width.clamp(floor, ceiling));
            cx.notify();
        }
    }

    fn filter_row(&self, index: usize, column: &PanelFilter, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let (open, clear) = (column.id.clone(), column.id.clone());
        // The button the menu last opened from takes the keyboard back.
        let back = (self.tool_panel.as_ref())
            .filter(|panel| panel.menu_from.as_ref() == Some(&column.id))
            .map(|panel| panel.menu_focus.clone());
        let edit = Button::new(("filter-panel-edit", index))
            .debug_selector(move || format!("filter-panel-edit-{index}"))
            .xsmall()
            .ghost()
            .label(column.title.clone())
            .icon(IconName::ChevronDown)
            .tooltip(column.title.clone())
            .disabled(column.shown_at.is_none())
            .on_click(cx.listener(move |this, _: &ClickEvent, window, cx| {
                this.panel_open_filter(&open, window, cx)
            }));
        let edit = match back {
            Some(focus) => edit.track_focus(&focus),
            None => edit,
        };
        let mut marks = Vec::new();
        if column.condition.is_some() {
            marks.push("Filtered");
        }
        if column.shown_at.is_none() {
            marks.push("Hidden");
        }
        let clear = column.condition.is_some().then(|| {
            Button::new(("filter-panel-clear", index))
                .debug_selector(move || format!("filter-panel-clear-{index}"))
                .xsmall()
                .ghost()
                .icon(IconName::Close)
                .accessibility_label("Clear filter")
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.panel_clear_filter(&clear, cx)
                }))
        });
        div()
            .id(("filter-panel-row", index))
            .debug_selector(move || format!("filter-panel-row-{index}"))
            .role(ui::a11y::Role::Group)
            .aria_label(column.label())
            .flex()
            .flex_col()
            .px_1()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(div().flex_1().min_w_0().overflow_hidden().child(edit))
                    .children(
                        marks.into_iter().map(|mark| {
                            div().text_xs().text_color(theme.muted_foreground).child(mark)
                        }),
                    )
                    .children(clear),
            )
            .children((!column.summary.is_empty()).then(|| {
                div()
                    .pl_2()
                    .text_xs()
                    .text_color(theme.muted_foreground)
                    .child(column.summary.clone())
            }))
            .into_any_element()
    }

    /// The filter tab's body: clear all and the list of columns, of
    /// which only the rows in view are made; or, while a column's menu
    /// is open in the panel, a button back to the list and the menu.
    pub(crate) fn filters_body(&mut self, window: &Window, cx: &mut Context<Self>) -> ui::Div {
        if let Some(menu) = self.docked_filter_menu(window, cx) {
            let back = Button::new("filter-panel-back")
                .debug_selector(|| "filter-panel-back".into())
                .xsmall()
                .ghost()
                .icon(IconName::ChevronLeft)
                .label("All filters")
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.close_filter_menu(window, cx)
                }));
            return div().flex().flex_col().flex_1().min_h_0().gap_2().child(back).child(menu);
        }
        let Some(panel) = self.tool_panel.as_ref() else { return div() };
        let scroll = panel.scroll.clone();
        let listed = self.filter_panel_columns(cx);
        let any = !self.state.read(cx).column_filters().is_empty();
        let view = cx.entity();
        let rows = listed.clone();
        let list =
            uniform_list("filter-panel-list", listed.len(), move |range, _, cx: &mut App| {
                view.update(cx, |this, cx| {
                    range
                        .filter_map(|index| Some(this.filter_row(index, rows.get(index)?, cx)))
                        .collect::<Vec<_>>()
                })
            })
            .track_scroll(&scroll)
            .flex_1()
            .min_h_0();
        let clear = Button::new("filter-panel-clear-all")
            .debug_selector(|| "filter-panel-clear-all".into())
            .xsmall()
            .ghost()
            .label("Clear all")
            .disabled(!any)
            .on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.state.update(cx, |state, cx| state.clear_filters(cx))
            }));
        // The view's filter changes are undone here, apart from edits.
        let (undo, redo) = {
            let state = self.state.read(cx);
            (state.can_undo_filters(), state.can_redo_filters())
        };
        let step = |id: &'static str, label: &'static str, on: bool, back: bool| {
            Button::new(id)
                .debug_selector(move || id.into())
                .xsmall()
                .ghost()
                .label(label)
                .disabled(!on)
                .on_click(cx.listener(move |this, _: &ClickEvent, _, cx| {
                    this.state.update(cx, |state, cx| match back {
                        true => state.undo_filters(cx),
                        false => state.redo_filters(cx),
                    });
                }))
        };
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_h_0()
            .gap_2()
            .child(
                div()
                    .flex()
                    .gap_1()
                    .child(clear)
                    .child(step("filter-panel-undo", "Undo", undo, true))
                    .child(step("filter-panel-redo", "Redo", redo, false)),
            )
            .child(list)
    }
}
