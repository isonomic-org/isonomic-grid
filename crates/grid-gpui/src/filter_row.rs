// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The filter row: a row of the header, under the titles, with a
//! filter control per column chosen by its type. Typing in one sets
//! that column's condition in the view; clearing it removes it. Only
//! the columns in view have a control, placed by the last frame's
//! layout, so the row scrolls with the columns and stays with the
//! header.

use std::collections::HashMap;

use grid_core::{ColumnId, ColumnSpec, ColumnType, Condition, ConditionKind, Value};
use grid_formats::parse_condition;
use ui::base::input::{InputEvent, InputState};
use ui::{AppContext as _, Context, Entity, Focusable as _, Window};

use crate::state::GridState;
use crate::view::GridView;

/// The most characters a filter control keeps: a longer paste is cut.
pub const MOST_FILTER_CHARS: usize = 1_000;

/// What a column's control in the filter row is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Control {
    /// A field whose text the column's values contain.
    Contains,
    /// A field read as one of the column's values.
    Equals,
    /// A switch through any, yes and no.
    YesNo,
}

/// The control a column has by the conditions its type offers: a
/// contains field, else an equals field, a switch for yes or no, or
/// `None`.
pub(crate) fn control(spec: &ColumnSpec, kinds: &[ConditionKind]) -> Option<Control> {
    match spec.ty {
        ColumnType::Bool => Some(Control::YesNo),
        _ if kinds.contains(&ConditionKind::Contains) => Some(Control::Contains),
        _ if kinds.contains(&ConditionKind::Equals) => Some(Control::Equals),
        _ => None,
    }
}

impl GridView {
    /// The control a shown column has in the filter row.
    pub(crate) fn control_of(&self, spec: &ColumnSpec, cx: &ui::App) -> Option<Control> {
        control(spec, &self.state.read(cx).types().resolve(spec).conditions)
    }
}

/// The filter row's fields, made the first time each column shows.
#[derive(Default)]
pub(crate) struct FilterRow {
    pub(crate) fields: HashMap<ColumnId, Entity<InputState>>,
    /// The condition each field last set, to notice one set elsewhere.
    pub(crate) set: HashMap<ColumnId, Option<Condition>>,
    /// The controls the last frame made.
    pub(crate) drawn: usize,
}

impl GridState {
    /// Shows or hides the filter row under the titles.
    pub fn set_filter_row(&mut self, on: bool, cx: &mut Context<Self>) {
        self.filter_row = on;
        cx.notify();
    }

    /// Whether the filter row shows.
    pub fn filter_row(&self) -> bool {
        self.filter_row
    }

    /// How many rows of the header lie under the titles.
    pub(crate) fn filter_rows(&self) -> usize {
        usize::from(self.filter_row)
    }

    /// The header's rows: column groups, titles and the filter row.
    pub(crate) fn header_rows(&self) -> usize {
        1 + self.header_levels() + self.filter_rows()
    }
}

impl GridView {
    /// How many filter controls the last frame made: one per column in
    /// view that has one, however many columns there are.
    pub fn filter_row_controls(&self) -> usize {
        self.filter_row.drawn
    }

    /// What a shown column's filter field holds, once it has one.
    pub fn filter_row_text(&self, column: usize, cx: &ui::App) -> Option<String> {
        let id = self.state.read(cx).spec(column)?.id.clone();
        Some(self.filter_row.fields.get(&id)?.read(cx).value().to_string())
    }

    /// The field of a column's filter control, made when first asked.
    pub(crate) fn filter_field(
        &mut self,
        spec: &ColumnSpec,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        if let Some(field) = self.filter_row.fields.get(&spec.id) {
            return field.clone();
        }
        let placeholder = match self.control_of(spec, cx) {
            Some(Control::Contains) => "Contains…",
            _ => "Equals…",
        };
        let field = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let id = spec.id.clone();
        cx.subscribe_in(&field, window, move |this, field, event: &InputEvent, window, cx| {
            if matches!(event, InputEvent::Change) {
                this.row_typed(&id, field, window, cx);
            }
        })
        .detach();
        self.filter_row.fields.insert(spec.id.clone(), field.clone());
        field
    }

    /// Sets a column's condition from what its field holds: none when
    /// empty. Text that does not read as the column's type leaves the
    /// condition as it was.
    fn row_typed(
        &mut self,
        id: &ColumnId,
        field: &Entity<InputState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let text = field.read(cx).value().to_string();
        if text.chars().count() > MOST_FILTER_CHARS {
            let cut: String = text.chars().take(MOST_FILTER_CHARS).collect();
            field.update(cx, |field, cx| field.set_value(cut, window, cx));
            return;
        }
        let Some(spec) = self.state.read(cx).table().specs().iter().find(|s| s.id == *id).cloned()
        else {
            return;
        };
        let kind = match self.control_of(&spec, cx) {
            Some(Control::Contains) => ConditionKind::Contains,
            _ => ConditionKind::Equals,
        };
        let Ok(condition) = parse_condition(kind, text.trim(), "", &spec) else { return };
        self.set_row_filter(id, condition, cx);
    }

    fn set_row_filter(&mut self, id: &ColumnId, to: Option<Condition>, cx: &mut Context<Self>) {
        let set = self.state.update(cx, |state, cx| state.try_column_filter(id, to.clone(), cx));
        if set.is_ok() {
            self.filter_row.set.insert(id.clone(), to);
        }
    }

    /// Moves a yes-or-no column's switch on: any, yes, no, any.
    pub(crate) fn filter_switch(&mut self, id: &ColumnId, cx: &mut Context<Self>) {
        let now = self.state.read(cx).column_filter(id).cloned();
        let next = match now {
            Some(Condition::Equals(Value::Bool(true))) => {
                Some(Condition::Equals(Value::Bool(false)))
            }
            Some(Condition::Equals(Value::Bool(false))) => None,
            _ => Some(Condition::Equals(Value::Bool(true))),
        };
        self.set_row_filter(id, next, cx);
    }

    /// Empties a field whose condition was changed elsewhere, as from
    /// the column's menu or by clearing every filter.
    pub(crate) fn follow_row_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let stale: Vec<ColumnId> = (self.filter_row.set.iter())
            .filter(|(id, set)| self.state.read(cx).column_filter(id) != set.as_ref())
            .map(|(id, _)| id.clone())
            .collect();
        for id in stale {
            self.filter_row.set.remove(&id);
            if let Some(field) = self.filter_row.fields.get(&id) {
                field.update(cx, |field, cx| field.set_value("", window, cx));
            }
        }
    }

    /// Shows or hides the filter row.
    pub(crate) fn toggle_filter_row(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let on = !self.state.read(cx).filter_row();
        self.state.update(cx, |state, cx| state.set_filter_row(on, cx));
        if !on {
            window.focus(&self.focus, cx);
        }
    }

    /// Gives the keyboard to the active cell's column's filter field,
    /// showing the row first, or back to the cells from the row.
    pub(crate) fn focus_filter_row(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.state.update(cx, |state, cx| state.set_filter_row(true, cx));
        let column = self.state.read(cx).selection().active.column;
        self.focus_filter_field(column, window, cx);
    }

    /// Gives the keyboard to a shown column's field, if it has one.
    /// Returns whether it did.
    pub(crate) fn focus_filter_field(
        &mut self,
        column: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(spec) = self.state.read(cx).spec(column).cloned() else { return false };
        if !matches!(self.control_of(&spec, cx), Some(Control::Contains | Control::Equals)) {
            return false;
        }
        let field = self.filter_field(&spec, window, cx);
        field.focus_handle(cx).focus(window, cx);
        cx.notify();
        true
    }

    /// The shown column whose filter field holds the keyboard.
    pub(crate) fn focused_filter(&self, window: &Window, cx: &ui::App) -> Option<usize> {
        let shown = self.state.read(cx).shown_columns();
        shown.iter().position(|id| {
            (self.filter_row.fields.get(id))
                .is_some_and(|field| field.focus_handle(cx).is_focused(window))
        })
    }

    /// Moves the keyboard to the next field along the row, or back, or
    /// to the cells past the last one.
    pub(crate) fn filter_row_step(
        &mut self,
        back: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let count = self.state.read(cx).column_count();
        let mut at = self.focused_filter(window, cx);
        loop {
            at = match (at, back) {
                (Some(at), false) => Some(at + 1).filter(|at| *at < count),
                (Some(at), true) => at.checked_sub(1),
                (None, _) => None,
            };
            match at {
                Some(column) if self.focus_filter_field(column, window, cx) => return,
                Some(_) => continue,
                None => {
                    window.focus(&self.focus, cx);
                    return cx.notify();
                }
            }
        }
    }
}
