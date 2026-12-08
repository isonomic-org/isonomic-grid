// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A column's filter menu: the conditions its type offers, fields for
//! what a condition is measured against, the spans of days a date
//! offers, and a checklist of the column's values with the rows each
//! would keep. The menu holds a draft; nothing changes in the view
//! until it is applied.

use std::cmp::Ordering;

use grid_core::conditions_for;
use grid_core::{
    ColumnId, ColumnSpec, Condition, ConditionKind, DatePreset, Value, ViewQuery, compare,
};
use grid_formats::{condition_operands, display_value, parse_condition};
use grid_query::{Facet, facet_over};
use ui::base::input::{InputEvent, InputState};
use ui::{AppContext as _, Context, Entity, Focusable as _, InteractiveElement, Window};

use crate::actions::{BuildFilter, ClearColumnFilter, ClearFilters, FilterColumn};

use crate::view::GridView;

/// How many of a column's values the checklist draws at once; a
/// needle finds the rest.
pub(crate) const CHECKLIST_ROWS: usize = 200;

/// The spans of days a date column's menu offers, in menu order.
pub(crate) const PRESETS: &[DatePreset] = &[
    DatePreset::Today,
    DatePreset::Yesterday,
    DatePreset::Tomorrow,
    DatePreset::ThisWeek,
    DatePreset::LastWeek,
    DatePreset::NextWeek,
    DatePreset::ThisMonth,
    DatePreset::LastMonth,
    DatePreset::NextMonth,
    DatePreset::ThisYear,
    DatePreset::LastYear,
    DatePreset::NextYear,
    DatePreset::LastDays(7),
    DatePreset::LastDays(30),
    DatePreset::NextDays(7),
    DatePreset::NextDays(30),
];

pub(crate) fn kind_label(kind: ConditionKind) -> &'static str {
    match kind {
        ConditionKind::Equals => "Equals",
        ConditionKind::NotEquals => "Does not equal",
        ConditionKind::Less => "Less than",
        ConditionKind::AtMost => "At most",
        ConditionKind::Greater => "Greater than",
        ConditionKind::AtLeast => "At least",
        ConditionKind::Between => "Between",
        ConditionKind::Contains => "Contains",
        ConditionKind::NotContains => "Does not contain",
        ConditionKind::StartsWith => "Starts with",
        ConditionKind::IsEmpty => "Is empty",
        ConditionKind::IsNotEmpty => "Is not empty",
        ConditionKind::InSet => "Values",
        ConditionKind::Within => "Date range",
    }
}

pub(crate) fn preset_label(preset: DatePreset) -> String {
    match preset {
        DatePreset::Today => "Today".into(),
        DatePreset::Yesterday => "Yesterday".into(),
        DatePreset::Tomorrow => "Tomorrow".into(),
        DatePreset::ThisWeek => "This week".into(),
        DatePreset::LastWeek => "Last week".into(),
        DatePreset::NextWeek => "Next week".into(),
        DatePreset::ThisMonth => "This month".into(),
        DatePreset::LastMonth => "Last month".into(),
        DatePreset::NextMonth => "Next month".into(),
        DatePreset::ThisYear => "This year".into(),
        DatePreset::LastYear => "Last year".into(),
        DatePreset::NextYear => "Next year".into(),
        DatePreset::LastDays(days) => format!("Last {days} days"),
        DatePreset::NextDays(days) => format!("Next {days} days"),
    }
}

/// A value as the checklist names it.
pub(crate) fn value_label(value: &Value, spec: &ColumnSpec) -> String {
    match display_value(value, spec) {
        _ if value.is_null() => "(Empty)".to_owned(),
        text if text.is_empty() => "(Blank)".to_owned(),
        text => text,
    }
}

fn same(a: &Value, b: &Value) -> bool {
    compare(a, b) == Ordering::Equal
}

/// An open filter menu.
pub(crate) struct FilterMenu {
    pub(crate) column: usize,
    pub(crate) id: ColumnId,
    pub(crate) spec: ColumnSpec,
    pub(crate) kinds: &'static [ConditionKind],
    pub(crate) kind: ConditionKind,
    pub(crate) first: Entity<InputState>,
    pub(crate) second: Entity<InputState>,
    pub(crate) needle: Entity<InputState>,
    pub(crate) preset: DatePreset,
    /// The values checked, or `None` for all of them: no condition.
    pub(crate) chosen: Option<Vec<Value>>,
    /// Every value, nulls last, for unchecking one out of all.
    pub(crate) every: Vec<Value>,
    /// The values listed under the needle, with the rows each keeps.
    pub(crate) facet: Option<Facet>,
    pub(crate) error: Option<String>,
    /// The fields' text when the error was given.
    pub(crate) refused: Option<String>,
}

impl FilterMenu {
    pub(crate) fn checked(&self, value: &Value) -> bool {
        self.chosen.as_ref().is_none_or(|chosen| chosen.iter().any(|c| same(c, value)))
    }

    /// Checks or unchecks one value.
    pub(crate) fn toggle(&mut self, value: &Value) {
        let mut chosen = self.chosen.take().unwrap_or_else(|| self.every.clone());
        match chosen.iter().position(|c| same(c, value)) {
            Some(at) => _ = chosen.remove(at),
            None => chosen.push(value.clone()),
        }
        let all = chosen.len() == self.every.len()
            && self.every.iter().all(|v| chosen.iter().any(|c| same(c, v)));
        self.chosen = (!all).then_some(chosen);
    }

    /// The listed values with their counts, the empty cells last.
    pub(crate) fn listed(&self) -> Vec<(Value, usize)> {
        let Some(facet) = &self.facet else { return Vec::new() };
        let mut out = facet.values.clone();
        if facet.nulls > 0 {
            out.push((Value::Null, facet.nulls));
        }
        out
    }

    fn typed(&self, cx: &ui::App) -> String {
        format!("{}\n{}", self.first.read(cx).value(), self.second.read(cx).value())
    }

    /// The condition the draft stands for, `None` for none, or why it
    /// cannot be read.
    fn condition(&self, cx: &ui::App) -> Result<Option<Condition>, String> {
        match self.kind {
            ConditionKind::InSet => Ok(self.chosen.clone().map(Condition::InSet)),
            ConditionKind::Within => Ok(Some(Condition::Within(self.preset))),
            kind => {
                let first = self.first.read(cx).value().to_string();
                let second = self.second.read(cx).value().to_string();
                parse_condition(kind, &first, &second, &self.spec).map_err(|e| e.to_string())
            }
        }
    }
}

impl GridView {
    /// Opens the filter menu of a shown column, starting from the
    /// condition it has.
    pub fn open_filter_menu(&mut self, column: usize, window: &mut Window, cx: &mut Context<Self>) {
        if !self.state.update(cx, |state, cx| state.commit_edit(cx)) {
            return;
        }
        let Some(spec) = self.state.read(cx).spec(column).cloned() else { return };
        self.builder = None;
        let kinds = conditions_for(spec.ty);
        let Some(&default) = kinds.iter().find(|k| **k == ConditionKind::InSet).or(kinds.first())
        else {
            return;
        };
        let current = self.state.read(cx).column_filter(&spec.id).cloned();
        let (first_text, second_text) =
            current.as_ref().map(|c| condition_operands(c, &spec)).unwrap_or_default();
        let field = |text: String,
                     placeholder: &'static str,
                     window: &mut Window,
                     cx: &mut Context<Self>| {
            let input = cx.new(|cx| {
                let mut input = InputState::new(window, cx).placeholder(placeholder);
                input.set_value(text, window, cx);
                input
            });
            cx.subscribe_in(&input, window, Self::filter_typed).detach();
            input
        };
        let first = field(first_text, "Value", window, cx);
        let second = field(second_text, "Value", window, cx);
        let needle = field(String::new(), "Search values", window, cx);
        let facet = self.state.read(cx).facet(column, "");
        // Every value of the column, whatever the other filters keep,
        // so that unchecking one keeps the rest even where another
        // filter hides them now.
        let every =
            facet_over(self.state.read(cx).table(), &ViewQuery::default(), None, &spec.id, "")
                .map(|all| {
                    let nulls = (all.nulls > 0).then_some(Value::Null);
                    all.values.into_iter().map(|(value, _)| value).chain(nulls).collect()
                })
                .unwrap_or_default();
        let menu = FilterMenu {
            column,
            id: spec.id.clone(),
            kinds,
            kind: current.as_ref().map_or(default, Condition::kind),
            first,
            second,
            needle,
            preset: match current {
                Some(Condition::Within(preset)) => preset,
                _ => DatePreset::Today,
            },
            chosen: match &current {
                Some(Condition::InSet(values)) => Some(values.clone()),
                _ => None,
            },
            every,
            facet,
            error: None,
            refused: None,
            spec,
        };
        let focus = match menu.kind {
            ConditionKind::InSet => menu.needle.clone(),
            _ => menu.first.clone(),
        };
        self.filter_menu = Some(menu);
        focus.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    /// Closes the menu without changing the view.
    pub(crate) fn close_filter_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.filter_menu = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Sets the column's condition from the draft and closes the menu,
    /// or keeps it open and says why the condition was refused.
    pub(crate) fn apply_filter_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = &self.filter_menu else { return };
        let id = menu.id.clone();
        let applied = menu.condition(cx).and_then(|condition| {
            self.state.update(cx, |state, cx| state.try_column_filter(&id, condition, cx))
        });
        match applied {
            Ok(()) => self.close_filter_menu(window, cx),
            Err(why) => {
                let typed = self.filter_menu.as_ref().map(|menu| menu.typed(cx));
                if let Some(menu) = &mut self.filter_menu {
                    menu.error = Some(why);
                    menu.refused = typed;
                }
                cx.notify();
            }
        }
    }

    /// Clears the column's condition and closes the menu.
    pub(crate) fn clear_filter_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = &self.filter_menu else { return };
        let id = menu.id.clone();
        self.state.update(cx, |state, cx| state.try_column_filter(&id, None, cx)).ok();
        self.close_filter_menu(window, cx);
    }

    pub(crate) fn with_filter_menu(
        &mut self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut FilterMenu),
    ) {
        if let Some(menu) = &mut self.filter_menu {
            f(menu);
            menu.error = None;
            menu.refused = None;
            cx.notify();
        }
    }

    fn filter_typed(
        &mut self,
        input: &Entity<InputState>,
        event: &InputEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(menu) = &self.filter_menu else { return };
        match event {
            InputEvent::PressEnter { .. } => self.apply_filter_menu(window, cx),
            InputEvent::Change if *input == menu.needle => {
                let needle = input.read(cx).value().to_string();
                let facet = self.state.read(cx).facet(menu.column, &needle);
                self.with_filter_menu(cx, |menu| menu.facet = facet);
            }
            // Typing clears a refusal, once the text is not what was
            // refused.
            InputEvent::Change => {
                let typed = menu.typed(cx);
                if menu.refused.as_ref().is_some_and(|refused| *refused != typed) {
                    self.with_filter_menu(cx, |_| {});
                }
            }
            _ => {}
        }
    }

    /// Answers the filter actions on the grid.
    /// Answers them on the grid's body, so that they reach the view
    /// from the cells and from the menus and builder beside them.
    pub(crate) fn filter_actions<E: InteractiveElement>(
        &self,
        grid: E,
        cx: &mut Context<Self>,
    ) -> E {
        grid.on_action(cx.listener(|this, _: &FilterColumn, window, cx| {
            let column = this.menu_target(cx);
            this.open_filter_menu(column, window, cx)
        }))
        .on_action(cx.listener(|this, _: &ClearColumnFilter, _, cx| {
            let column = this.menu_target(cx);
            this.state.update(cx, |state, cx| {
                if let Some(id) = state.spec(column).map(|spec| spec.id.clone()) {
                    _ = state.try_column_filter(&id, None, cx);
                }
            })
        }))
        .on_action(cx.listener(|this, _: &ClearFilters, _, cx| {
            this.state.update(cx, |state, cx| state.clear_filters(cx))
        }))
        .on_action(cx.listener(|this, _: &BuildFilter, window, cx| this.open_builder(window, cx)))
    }

    /// The column whose filter menu is open.
    pub fn filter_menu_column(&self) -> Option<usize> {
        self.filter_menu.as_ref().map(|menu| menu.column)
    }

    /// Why the open menu's condition was refused, if it was.
    pub fn filter_menu_error(&self) -> Option<String> {
        self.filter_menu.as_ref()?.error.clone()
    }

    /// The checklist of the open menu: each value's label, the rows it
    /// keeps among those the other filters keep, and whether it is
    /// checked.
    pub fn filter_menu_values(&self) -> Vec<(String, usize, bool)> {
        let Some(menu) = &self.filter_menu else { return Vec::new() };
        let listed = menu.listed().into_iter().take(CHECKLIST_ROWS);
        listed
            .map(|(value, count)| (value_label(&value, &menu.spec), count, menu.checked(&value)))
            .collect()
    }
}
