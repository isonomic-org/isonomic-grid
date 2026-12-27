// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A column's filter menu: the conditions its type offers, fields for
//! what a condition is measured against, the spans of days a date
//! offers, and a checklist of the column's values with the rows each
//! would keep. The menu holds a draft; nothing changes in the view
//! until it is applied.

use std::cmp::Ordering;

use grid_core::{ColumnId, ColumnSpec, Condition, ConditionKind, DatePreset, Value, compare};
use grid_formats::{condition_operands, display_value, parse_condition};
use grid_query::Facet;
use ui::base::input::{InputEvent, InputState};
use ui::{
    AppContext as _, Context, Entity, FocusHandle, Focusable as _, InteractiveElement,
    ScrollHandle, Window,
};

use crate::actions::{BuildFilter, ClearColumnFilter, ClearFilters, FilterColumn};
use crate::builder_text::{TextTest, text_filter};

use crate::paged_asks::Lookup;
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
        _ => "Date range".into(),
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

/// What a column's checklist keeps: only the values named, or every
/// value but those. Unchecking one value out of all of them names only
/// that one, so the column's values need not all be known, however
/// many there are, and a value added later is kept.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Checklist {
    /// Whether `values` are the ones left out rather than kept.
    pub(crate) except: bool,
    pub(crate) values: Vec<Value>,
}

impl Checklist {
    /// Every value checked: no condition.
    pub(crate) fn all() -> Self {
        Self { except: true, values: Vec::new() }
    }

    pub(crate) fn none() -> Self {
        Self { except: false, values: Vec::new() }
    }

    pub(crate) fn is_all(&self) -> bool {
        self.except && self.values.is_empty()
    }

    pub(crate) fn is_none(&self) -> bool {
        !self.except && self.values.is_empty()
    }

    pub(crate) fn checked(&self, value: &Value) -> bool {
        self.except != self.values.iter().any(|v| same(v, value))
    }

    /// Checks or unchecks one value.
    pub(crate) fn toggle(&mut self, value: &Value) {
        match self.values.iter().position(|v| same(v, value)) {
            Some(at) => _ = self.values.remove(at),
            None => self.values.push(value.clone()),
        }
    }

    fn from_condition(condition: Option<&Condition>) -> Self {
        match condition {
            Some(Condition::InSet(values)) => Self { except: false, values: values.clone() },
            Some(Condition::NotInSet(values)) => Self { except: true, values: values.clone() },
            _ => Self::all(),
        }
    }

    /// The condition the checklist stands for, `None` when it keeps
    /// every value.
    pub(crate) fn condition(&self) -> Option<Condition> {
        match self.except {
            _ if self.is_all() => None,
            true => Some(Condition::NotInSet(self.values.clone())),
            false => Some(Condition::InSet(self.values.clone())),
        }
    }
}

/// An open filter menu.
pub(crate) struct FilterMenu {
    pub(crate) column: usize,
    pub(crate) id: ColumnId,
    pub(crate) spec: ColumnSpec,
    pub(crate) kinds: Vec<ConditionKind>,
    pub(crate) kind: ConditionKind,
    /// A text test chosen in place of a condition, on text and choice
    /// columns: the kind is the one it keeps beside it.
    pub(crate) text: Option<TextTest>,
    /// "Match case", where the kind or text test can.
    pub(crate) exact: bool,
    /// A registered filter chosen in place of a kind, by name.
    pub(crate) named: Option<String>,
    pub(crate) first: Entity<InputState>,
    pub(crate) second: Entity<InputState>,
    pub(crate) needle: Entity<InputState>,
    pub(crate) preset: DatePreset,
    pub(crate) checklist: Checklist,
    /// The values listed under the needle, with the rows each keeps.
    pub(crate) facet: Option<Facet>,
    /// A paged source has been asked for the values and has not
    /// answered.
    pub(crate) waiting: bool,
    /// Why the values are not listed, when they cannot be.
    pub(crate) unlisted: Option<String>,
    pub(crate) error: Option<String>,
    /// The fields' text when the error was given.
    pub(crate) refused: Option<String>,
    /// The menu's scroll, when the window is too short for all of it.
    pub(crate) scroll: ScrollHandle,
    /// The checklist's scroll.
    pub(crate) list: ScrollHandle,
    /// One handle around each part of the menu and each checklist row,
    /// to tell which holds the keyboard focus.
    pub(crate) parts: Vec<FocusHandle>,
    pub(crate) rows: Vec<FocusHandle>,
    /// The part and row last scrolled to for the focus.
    pub(crate) revealed: (Option<usize>, Option<usize>),
}

impl FilterMenu {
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
            ConditionKind::InSet => Ok(self.checklist.condition()),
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
        let kinds = self.state.read(cx).types().resolve(&spec).conditions.clone();
        let Some(&default) = kinds.iter().find(|k| **k == ConditionKind::InSet).or(kinds.first())
        else {
            return;
        };
        // The draft starts from the column's sections: the condition's
        // fields and the value list's checks, on the condition's kind
        // when only it is set.
        let mut sections = self.state.read(cx).column_sections(&spec.id);
        // A text test the menu set stands for the condition section.
        let text = self.state.read(cx).menu_text(&spec.id);
        if let Some((condition, ..)) = &text {
            sections.condition = Some(condition.clone());
        }
        let current = match &sections.values {
            Some(_) => sections.values.clone(),
            None => sections.condition.clone(),
        };
        let named = self.state.read(cx).menu_named(&spec.id);
        let (first_text, second_text) = match &named {
            Some((_, [first, second])) => (first.clone(), second.clone()),
            None => (sections.condition.as_ref())
                .map(|c| condition_operands(c, &spec))
                .unwrap_or_default(),
        };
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
        self.state.update(cx, |state, _| state.forget_facets());
        let menu = FilterMenu {
            column,
            id: spec.id.clone(),
            kinds,
            kind: current.as_ref().map_or(default, Condition::kind),
            text: text.as_ref().and_then(|(_, test, _)| *test),
            exact: text.as_ref().is_some_and(|(_, _, exact)| *exact),
            named: named.map(|(name, _)| name),
            first,
            second,
            needle,
            preset: match sections.condition {
                Some(Condition::Within(preset)) => preset,
                _ => DatePreset::Today,
            },
            checklist: Checklist::from_condition(sections.values.as_ref()),
            facet: None,
            waiting: false,
            unlisted: None,
            error: None,
            refused: None,
            spec,
            scroll: ScrollHandle::new(),
            list: ScrollHandle::new(),
            parts: Vec::new(),
            rows: Vec::new(),
            revealed: (None, None),
        };
        let focus = match menu.kind {
            ConditionKind::InSet => menu.needle.clone(),
            _ => menu.first.clone(),
        };
        self.filter_menu = Some(menu);
        self.refresh_values(cx);
        focus.focus_handle(cx).focus(window, cx);
        cx.notify();
    }

    /// Closes the menu without changing the view.
    pub(crate) fn close_filter_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.filter_menu = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Sets the section of the column's filter the draft is for, the
    /// value list or the condition, leaving the other, and closes the
    /// menu; or keeps it open and says why the condition was refused.
    pub(crate) fn apply_filter_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = &self.filter_menu else { return };
        let id = menu.id.clone();
        let values = menu.kind == ConditionKind::InSet;
        let needle = menu.first.read(cx).value().to_string();
        let text = (!values).then(|| text_filter(&id, menu.kind, menu.text, menu.exact, &needle));
        // A test with no value to measure, as a condition with none,
        // clears the section.
        let blank = needle.is_empty() && menu.text != Some(TextTest::IsNull);
        let named = self.named_applied(menu, cx);
        let applied = match (named, text.flatten()) {
            (Some(named), _) => named.and_then(|filter| {
                self.state.update(cx, |state, cx| state.try_column_text(&id, Some(filter), cx))
            }),
            (None, Some(filter)) => self
                .state
                .update(cx, |state, cx| state.try_column_text(&id, (!blank).then_some(filter), cx)),
            (None, None) => menu.condition(cx).and_then(|condition| {
                self.state
                    .update(cx, |state, cx| state.try_column_section(&id, values, condition, cx))
            }),
        };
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

    /// Clears one section of the open menu's column, the value list or
    /// the condition, and keeps the menu open.
    pub(crate) fn clear_filter_section(&mut self, values: bool, cx: &mut Context<Self>) {
        let Some(menu) = &self.filter_menu else { return };
        let id = menu.id.clone();
        let cleared =
            self.state.update(cx, |state, cx| state.try_column_section(&id, values, None, cx));
        if cleared.is_ok() && values {
            self.with_filter_menu(cx, |menu| menu.checklist = Checklist::all());
        }
        self.refresh_values(cx);
        cx.notify();
    }

    /// Clears the column's condition and closes the menu.
    pub(crate) fn clear_filter_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(menu) = &self.filter_menu else { return };
        let id = menu.id.clone();
        self.state.update(cx, |state, cx| state.try_column_filter(&id, None, cx)).ok();
        self.close_filter_menu(window, cx);
    }

    /// Looks up the values the open menu lists under its needle: at
    /// once over a table, and over a paged source once it answers,
    /// which the menu waits for.
    pub(crate) fn refresh_values(&mut self, cx: &mut Context<Self>) {
        let Some(menu) = &self.filter_menu else { return };
        let (column, needle) = (menu.column, menu.needle.read(cx).value().to_string());
        let lookup = self.state.update(cx, |state, _| state.facet_lookup(column, &needle));
        let Some(menu) = &mut self.filter_menu else { return };
        menu.waiting = lookup == Lookup::Waiting;
        match lookup {
            Lookup::Ready(facet) => {
                menu.facet = Some(facet);
                menu.unlisted = None;
            }
            Lookup::Waiting => {}
            Lookup::Unavailable(why) => {
                menu.facet = None;
                menu.unlisted = Some(why);
            }
        }
        cx.notify();
    }

    /// Whether the open menu waits for a paged source's values.
    pub fn filter_menu_waiting(&self) -> bool {
        self.filter_menu.as_ref().is_some_and(|menu| menu.waiting)
    }

    /// Why the open menu lists no values, when they cannot be had.
    pub fn filter_menu_unlisted(&self) -> Option<String> {
        self.filter_menu.as_ref()?.unlisted.clone()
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
                self.with_filter_menu(cx, |_| {});
                self.refresh_values(cx);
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
        .on_action(cx.listener(|this, _: &crate::ToggleFilterPanel, window, cx| {
            this.toggle_panel(crate::PanelTab::Filters, window, cx)
        }))
        .on_action(
            cx.listener(|this, _: &crate::ToggleFilterRow, w, cx| this.toggle_filter_row(w, cx)),
        )
        .on_action(
            cx.listener(|this, _: &crate::FocusFilterRow, w, cx| this.focus_filter_row(w, cx)),
        )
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
            .map(|(value, count)| {
                (value_label(&value, &menu.spec), count, menu.checklist.checked(&value))
            })
            .collect()
    }
}
