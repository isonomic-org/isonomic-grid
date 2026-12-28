// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The column panel: a side panel that lists every column of the
//! table, shown or hidden, to show and hide, reorder, pin and group.
//! Each change applies at once through the grid's state, so it is part
//! of the view's state like the same change made from a title.
//!
//! The list keeps a hidden column where it stood when it was hidden,
//! so checking it again puts it back in its place.

use std::collections::HashMap;

use grid_core::{ColumnId, fold};
use ui::base::input::{InputEvent, InputState};
use ui::{AppContext as _, Context, Entity, FocusHandle, Focusable as _, Window};

use crate::view::GridView;

/// Which end of the grid a column is pinned to, if any.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PinSide {
    /// Not pinned: scrolls with the others.
    None,
    /// Pinned at the leading edge.
    Leading,
    /// Pinned at the trailing edge.
    Trailing,
}

/// A column as the panel lists it.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct PanelColumn {
    /// The column.
    pub id: ColumnId,
    /// Its title.
    pub title: String,
    /// Its place among the shown columns, or `None` while hidden.
    pub shown_at: Option<usize>,
    /// The end it is pinned to.
    pub pinned: PinSide,
    /// Whether the rows are grouped by it.
    pub grouped: bool,
}

/// What the side panel lists.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum PanelTab {
    /// Every column, to show, hide, reorder, pin and group.
    Columns,
    /// Every column's filter.
    Filters,
}

/// The open panel.
pub(crate) struct ToolPanel {
    /// What it lists.
    pub(crate) tab: PanelTab,
    /// Its width, once dragged from its edge.
    pub(crate) width: Option<ui::Pixels>,
    /// The field that narrows the list by name.
    pub(crate) search: Entity<InputState>,
    /// The list's own focus, which its keys answer in.
    pub(crate) focus: FocusHandle,
    /// The column the list's keys act on.
    pub(crate) current: Option<ColumnId>,
    /// The last thing the panel said: a refusal or a move.
    pub(crate) notice: Option<String>,
    /// Where each column hidden from the panel stood among the list.
    pub(crate) places: HashMap<ColumnId, usize>,
    /// The list's scroll.
    pub(crate) scroll: ui::UniformListScrollHandle,
    /// The column whose filter menu was last opened in the filter tab,
    /// and the focus its button takes back when the menu closes.
    pub(crate) menu_from: Option<ColumnId>,
    pub(crate) menu_focus: FocusHandle,
}

impl GridView {
    /// Opens the column panel, or closes it when open. Opening gives
    /// the keyboard to its search field; closing gives it back to the
    /// cells.
    pub fn toggle_column_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.toggle_panel(PanelTab::Columns, window, cx);
    }

    /// Opens the side panel on a tab, goes to that tab when the panel
    /// is open on the other, or closes it when open on that tab.
    pub fn toggle_panel(&mut self, tab: PanelTab, window: &mut Window, cx: &mut Context<Self>) {
        // A filter menu drawn in the panel goes with the tab.
        if self.filter_menu.as_ref().is_some_and(|menu| menu.docked) {
            self.filter_menu = None;
        }
        if let Some(panel) = &mut self.tool_panel
            && panel.tab != tab
        {
            panel.tab = tab;
            panel.current = None;
            panel.notice = None;
            // A button of the tab left behind gives the keyboard to the
            // search field, which both tabs keep.
            if panel.menu_focus.is_focused(window) {
                panel.search.focus_handle(cx).focus(window, cx);
            }
            return cx.notify();
        }
        if self.tool_panel.take().is_some() {
            window.focus(&self.focus, cx);
            cx.notify();
            return;
        }
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search columns"));
        cx.subscribe_in(&search, window, |this, _, event: &InputEvent, _, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(panel) = &mut this.tool_panel
            {
                panel.notice = None;
                cx.notify();
            }
        })
        .detach();
        search.focus_handle(cx).focus(window, cx);
        self.tool_panel = Some(ToolPanel {
            tab,
            width: None,
            search,
            focus: cx.focus_handle(),
            current: None,
            notice: None,
            places: HashMap::new(),
            scroll: Default::default(),
            menu_from: None,
            menu_focus: cx.focus_handle(),
        });
        cx.notify();
    }

    /// Whether the column panel is open.
    pub fn column_panel_open(&self) -> bool {
        self.panel_tab() == Some(PanelTab::Columns)
    }

    /// The tab the side panel is open on, if it is open.
    pub fn panel_tab(&self) -> Option<PanelTab> {
        self.tool_panel.as_ref().map(|panel| panel.tab)
    }

    /// The side panel's width, once dragged from its edge.
    pub fn panel_width(&self) -> Option<ui::Pixels> {
        self.tool_panel.as_ref()?.width
    }

    /// What the column panel last said, such as why it refused to hide
    /// the last column or where a column moved to.
    pub fn column_panel_notice(&self) -> Option<String> {
        self.tool_panel.as_ref()?.notice.clone()
    }

    /// Every column of the table in the panel's order: the shown ones
    /// in their order, each hidden one where it stood when hidden (or
    /// after the rest). Empty while the panel is closed.
    pub fn column_panel_columns(&self, cx: &ui::App) -> Vec<PanelColumn> {
        let Some(panel) = &self.tool_panel else { return Vec::new() };
        let state = self.state.read(cx);
        let specs = state.table().specs();
        let title = |id: &ColumnId| {
            specs.iter().find(|spec| spec.id == *id).map_or_else(String::new, |s| s.title.clone())
        };
        let shown = state.shown_columns();
        let (pins, _) = state.pins();
        let grouped = &state.query().group_by;
        let side = |at: usize| match at {
            at if at < pins.leading => PinSide::Leading,
            at if at + pins.trailing >= shown.len() => PinSide::Trailing,
            _ => PinSide::None,
        };
        let mut list: Vec<PanelColumn> = shown
            .iter()
            .enumerate()
            .map(|(at, id)| PanelColumn {
                id: id.clone(),
                title: title(id),
                shown_at: Some(at),
                pinned: side(at),
                grouped: grouped.contains(id),
            })
            .collect();
        let mut hidden: Vec<(usize, PanelColumn)> = state
            .hidden_columns()
            .into_iter()
            .enumerate()
            .map(|(order, id)| {
                let place = panel.places.get(&id).copied().unwrap_or(usize::MAX / 2 + order);
                let column = PanelColumn {
                    title: title(&id),
                    grouped: grouped.contains(&id),
                    id,
                    shown_at: None,
                    pinned: PinSide::None,
                };
                (place, column)
            })
            .collect();
        hidden.sort_by_key(|(place, _)| *place);
        for (place, column) in hidden {
            let at = place.min(list.len());
            list.insert(at, column);
        }
        list
    }

    /// The panel's columns whose titles hold what its search field
    /// holds, ignoring case and accents.
    pub fn column_panel_listed(&self, cx: &ui::App) -> Vec<PanelColumn> {
        let Some(panel) = &self.tool_panel else { return Vec::new() };
        let needle = fold(panel.search.read(cx).value().trim());
        let mut list = self.column_panel_columns(cx);
        list.retain(|column| fold(&column.title).contains(&needle));
        list
    }

    fn panel_notice(&mut self, notice: Option<String>, cx: &mut Context<Self>) {
        if let Some(panel) = &mut self.tool_panel {
            panel.notice = notice;
        }
        cx.notify();
    }

    /// Shows or hides a column from the panel. The last shown column
    /// stays, and the panel says so; a hidden column comes back where
    /// it stood in the list.
    pub fn panel_set_shown(&mut self, id: &ColumnId, shown: bool, cx: &mut Context<Self>) {
        let list = self.column_panel_columns(cx);
        let Some(index) = list.iter().position(|column| column.id == *id) else { return };
        match (shown, list[index].shown_at) {
            (false, Some(at)) => {
                if list.iter().filter(|column| column.shown_at.is_some()).count() <= 1 {
                    let notice = "At least one column stays shown".to_owned();
                    return self.panel_notice(Some(notice), cx);
                }
                self.state.update(cx, |state, cx| state.hide_column(at, cx));
                if let Some(panel) = &mut self.tool_panel {
                    panel.places.insert(id.clone(), index);
                }
            }
            (true, None) => {
                let at = list[..index].iter().filter(|column| column.shown_at.is_some()).count();
                self.state.update(cx, |state, cx| state.show_column(id, at, cx));
                if let Some(panel) = &mut self.tool_panel {
                    panel.places.remove(id);
                }
            }
            _ => {}
        }
        self.panel_notice(None, cx);
    }

    /// Shows every column, or with `false` hides all but the first one
    /// shown.
    pub fn panel_set_all_shown(&mut self, shown: bool, cx: &mut Context<Self>) {
        let list = self.column_panel_columns(cx);
        let ids: Vec<ColumnId> = list
            .iter()
            .filter(|column| column.shown_at.is_some() != shown)
            .map(|column| column.id.clone())
            .collect();
        let keep = list.iter().find(|column| column.shown_at.is_some()).map(|c| c.id.clone());
        for id in ids.iter().rev() {
            if !shown && Some(id) == keep.as_ref() {
                continue;
            }
            self.panel_set_shown(id, shown, cx);
        }
        let notice = (!shown).then(|| "At least one column stays shown".to_owned());
        self.panel_notice(notice, cx);
    }

    /// Moves a shown column to another place among the shown ones, and
    /// says where it went.
    pub fn panel_move(&mut self, id: &ColumnId, to: usize, cx: &mut Context<Self>) {
        let list = self.column_panel_columns(cx);
        let count = list.iter().filter(|column| column.shown_at.is_some()).count();
        let Some(column) = list.iter().find(|column| column.id == *id) else { return };
        let Some(from) = column.shown_at else { return };
        let to = to.min(count.saturating_sub(1));
        self.state.update(cx, |state, cx| state.move_column(from, to, cx));
        let notice = format!("{} moved to {} of {count}", column.title, to + 1);
        self.panel_notice(Some(notice), cx);
    }

    /// Pins a shown column at an end, or unpins it, moving it to the
    /// edge of the pinned columns at that end.
    pub fn panel_pin(&mut self, id: &ColumnId, to: PinSide, cx: &mut Context<Self>) {
        let list = self.column_panel_columns(cx);
        let Some(column) = list.iter().find(|column| column.id == *id) else { return };
        let (Some(mut at), from) = (column.shown_at, column.pinned) else { return };
        if from == to {
            return;
        }
        self.state.update(cx, |state, cx| {
            let count = state.column_count();
            let (pins, _) = state.pins();
            let (mut leading, mut trailing) = (pins.leading, pins.trailing);
            // Out of the pinned run it is in, to the edge of that run.
            match from {
                PinSide::Leading => {
                    state.move_column(at, leading - 1, cx);
                    at = leading - 1;
                    leading -= 1;
                }
                PinSide::Trailing => {
                    state.move_column(at, count - trailing, cx);
                    at = count - trailing;
                    trailing -= 1;
                }
                PinSide::None => {}
            }
            // Into the run it goes to, at its inner edge.
            match to {
                PinSide::Leading => {
                    state.move_column(at, leading, cx);
                    leading += 1;
                }
                PinSide::Trailing => {
                    state.move_column(at, count - trailing - 1, cx);
                    trailing += 1;
                }
                PinSide::None => {}
            }
            state.pin_columns(leading, trailing, cx);
        });
        self.panel_notice(None, cx);
    }

    /// Groups the rows by a column, after any grouping there is, or
    /// takes it out of the grouping.
    pub fn panel_group(&mut self, id: &ColumnId, group: bool, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| {
            let mut columns = state.query().group_by.clone();
            match (group, columns.iter().position(|column| column == id)) {
                (true, None) => columns.push(id.clone()),
                (false, Some(at)) => {
                    columns.remove(at);
                }
                _ => return,
            }
            state.group_by(columns, cx);
        });
        self.panel_notice(None, cx);
    }

    /// Moves the list's keyboard to the column `by` places on, among
    /// those listed.
    pub(crate) fn panel_step(&mut self, by: isize, cx: &mut Context<Self>) {
        let list = self.column_panel_listed(cx);
        let Some(panel) = &mut self.tool_panel else { return };
        if list.is_empty() {
            return;
        }
        let now = panel.current.as_ref().and_then(|id| list.iter().position(|c| c.id == *id));
        let next = match now {
            Some(at) => at.saturating_add_signed(by).min(list.len() - 1),
            None => 0,
        };
        panel.current = Some(list[next].id.clone());
        panel.scroll.scroll_to_item(next, ui::ScrollStrategy::Top);
        cx.notify();
    }

    /// Makes a column the list's current one and gives the list the
    /// keyboard.
    pub(crate) fn panel_focus_row(
        &mut self,
        id: &ColumnId,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(panel) = &mut self.tool_panel else { return };
        panel.current = Some(id.clone());
        panel.focus.focus(window, cx);
        cx.notify();
    }

    /// Moves the list's current column one place up or down among the
    /// shown ones.
    pub(crate) fn panel_move_current(&mut self, by: isize, cx: &mut Context<Self>) {
        let Some(id) = self.tool_panel.as_ref().and_then(|panel| panel.current.clone()) else {
            return;
        };
        let list = self.column_panel_columns(cx);
        let Some(at) = list.iter().find(|c| c.id == id).and_then(|c| c.shown_at) else { return };
        let Some(to) = at.checked_add_signed(by) else { return };
        self.panel_move(&id, to, cx);
    }

    /// Shows or hides the list's current column.
    pub(crate) fn panel_toggle_current(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.tool_panel.as_ref().and_then(|panel| panel.current.clone()) else {
            return;
        };
        let shown =
            self.column_panel_columns(cx).iter().any(|c| c.id == id && c.shown_at.is_some());
        self.panel_set_shown(&id, !shown, cx);
    }
}
