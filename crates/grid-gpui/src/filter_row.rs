// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The filter row: a row of the header, under the titles, with a
//! filter control per column chosen by its type. Typing in one sets
//! that column's condition in the view; clearing it removes it. Only
//! the columns in view have a control, placed by the last frame's
//! layout, so the row scrolls with the columns and stays with the
//! header. Each control has an operator the user can change, and
//! sets only the column's condition: its value list stays.

use std::collections::{BTreeMap, HashMap};

use grid_core::{ColumnId, ColumnSpec, ColumnType, Condition, ConditionKind, Value};
use grid_formats::parse_condition;
use ui::base::input::{InputEvent, InputState};
use ui::component::calendar::Date;
use ui::component::date_picker::{DatePickerEvent, DatePickerState};
use ui::{AppContext as _, Context, Entity, Focusable as _, Window};

use crate::filter_row_ops::{operators, takes_none};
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
    /// A list of a choice column's labels, with "Any" first.
    Choice,
    /// A date picker.
    Date,
}

/// The control a column has by the conditions its type offers: a
/// contains field, else a list of its labels for a choice, a date
/// picker for a date and an equals field for the rest, a switch for
/// yes or no, or `None`.
pub(crate) fn control(spec: &ColumnSpec, kinds: &[ConditionKind]) -> Option<Control> {
    match spec.ty {
        ColumnType::Bool => Some(Control::YesNo),
        _ if kinds.contains(&ConditionKind::Contains) => Some(Control::Contains),
        ColumnType::Choice if kinds.contains(&ConditionKind::Equals) => Some(Control::Choice),
        ColumnType::Date if kinds.contains(&ConditionKind::Equals) => Some(Control::Date),
        _ if kinds.contains(&ConditionKind::Equals) => Some(Control::Equals),
        _ => None,
    }
}

impl GridView {
    /// The control a shown column has in the filter row.
    pub(crate) fn control_of(&self, spec: &ColumnSpec, cx: &ui::App) -> Option<Control> {
        control(spec, &self.state.read(cx).types().resolve(spec).conditions)
    }

    /// The operators a column's control offers.
    pub(crate) fn operators_of(&self, spec: &ColumnSpec, cx: &ui::App) -> Vec<ConditionKind> {
        let kinds = &self.state.read(cx).types().resolve(spec).conditions;
        control(spec, kinds).map(|control| operators(control, kinds)).unwrap_or_default()
    }

    /// The operator a column's control tests by: the one chosen, else
    /// contains for a contains field and equals for the rest.
    pub(crate) fn operator_of(&self, spec: &ColumnSpec, cx: &ui::App) -> ConditionKind {
        if let Some(kind) = self.state.read(cx).filter_row_kinds.get(&spec.id) {
            return *kind;
        }
        match self.control_of(spec, cx) {
            Some(Control::Contains) => ConditionKind::Contains,
            _ => ConditionKind::Equals,
        }
    }

    /// The column's condition section, which the filter row sets.
    pub(crate) fn row_condition(&self, id: &ColumnId, cx: &ui::App) -> Option<Condition> {
        self.state.read(cx).column_sections(id).condition
    }
}

/// The filter row's fields, made the first time each column shows.
#[derive(Default)]
pub(crate) struct FilterRow {
    pub(crate) fields: HashMap<ColumnId, Entity<InputState>>,
    /// The date pickers of date columns.
    pub(crate) dates: HashMap<ColumnId, Entity<DatePickerState>>,
    /// Each field's placeholder, which names its operator.
    pub(crate) placeholders: HashMap<ColumnId, String>,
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

    /// The operators chosen in the filter row, to save: those of
    /// columns the table has.
    pub(crate) fn saved_filter_row_kinds(&self) -> BTreeMap<ColumnId, ConditionKind> {
        (self.filter_row_kinds.iter())
            .filter(|(id, _)| self.table().column_index(id).is_some())
            .map(|(id, kind)| (id.clone(), *kind))
            .collect()
    }

    /// Takes the operators of a saved view, after its filters: each of
    /// a column the table has and whose control offers it. One that
    /// takes no value is kept only while the column's condition is the
    /// one it set.
    pub(crate) fn restore_filter_row_kinds(&mut self, saved: &BTreeMap<ColumnId, ConditionKind>) {
        let mut kept = BTreeMap::new();
        for (id, kind) in saved {
            let Some(spec) = self.table().specs().iter().find(|spec| spec.id == *id) else {
                continue;
            };
            let kinds = &self.types().resolve(spec).conditions;
            let offered = control(spec, kinds).map(|c| operators(c, kinds)).unwrap_or_default();
            if !offered.contains(kind) {
                continue;
            }
            let condition = self.column_sections(id).condition;
            if takes_none(*kind) && condition.map(|c| c.kind()) != Some(*kind) {
                continue;
            }
            kept.insert(id.clone(), *kind);
        }
        self.filter_row_kinds = kept;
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

    /// The field of a column's filter control, made when first asked.
    pub(crate) fn filter_field(
        &mut self,
        spec: &ColumnSpec,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<InputState> {
        let placeholder =
            format!("{}…", crate::filter_menu::kind_label(self.operator_of(spec, cx)));
        if let Some(field) = self.filter_row.fields.get(&spec.id) {
            let field = field.clone();
            if self.filter_row.placeholders.get(&spec.id) != Some(&placeholder) {
                self.filter_row.placeholders.insert(spec.id.clone(), placeholder.clone());
                field.update(cx, |field, cx| field.set_placeholder(placeholder, window, cx));
            }
            return field;
        }
        self.filter_row.placeholders.insert(spec.id.clone(), placeholder.clone());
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

    /// The date picker of a date column's control, made when first
    /// asked. A date picked sets the column's condition by the
    /// control's operator; one cleared removes it.
    pub(crate) fn filter_date(
        &mut self,
        spec: &ColumnSpec,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<DatePickerState> {
        if let Some(picker) = self.filter_row.dates.get(&spec.id) {
            return picker.clone();
        }
        let picker = cx.new(|cx| DatePickerState::new(window, cx).date_format("%Y-%m-%d"));
        let id = spec.id.clone();
        cx.subscribe_in(&picker, window, move |this, _, event: &DatePickerEvent, _, cx| {
            let DatePickerEvent::Change(picked) = event;
            let text = picked.format("%Y-%m-%d").map(|text| text.to_string()).unwrap_or_default();
            this.row_read(&id, &text, cx);
        })
        .detach();
        self.filter_row.dates.insert(spec.id.clone(), picker.clone());
        picker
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
        self.row_read(id, &text, cx);
    }

    /// Sets a column's condition from a control's text, read by its
    /// operator: none when empty, but for an operator that takes no
    /// value, which sets it whatever the text. Text that does not read
    /// leaves the condition as it was.
    pub(crate) fn row_read(&mut self, id: &ColumnId, text: &str, cx: &mut Context<Self>) {
        let Some(spec) = self.state.read(cx).table().specs().iter().find(|s| s.id == *id).cloned()
        else {
            return;
        };
        let kind = self.operator_of(&spec, cx);
        let Ok(condition) = parse_condition(kind, text.trim(), "", &spec) else { return };
        self.set_row_filter(id, condition, cx);
    }

    /// What a column's control holds now, as text its operator reads.
    pub(crate) fn row_text(&self, spec: &ColumnSpec, cx: &ui::App) -> String {
        if let Some(field) = self.filter_row.fields.get(&spec.id) {
            return field.read(cx).value().to_string();
        }
        if let Some(picker) = self.filter_row.dates.get(&spec.id) {
            let picked = picker.read(cx).date_time().format("%Y-%m-%d");
            return picked.map(|text| text.to_string()).unwrap_or_default();
        }
        match self.row_condition(&spec.id, cx) {
            Some(
                Condition::Equals(Value::Choice(at)) | Condition::NotEquals(Value::Choice(at)),
            ) => spec.choices.get(at as usize).cloned().unwrap_or_default(),
            _ => String::new(),
        }
    }

    fn set_row_filter(&mut self, id: &ColumnId, to: Option<Condition>, cx: &mut Context<Self>) {
        let set =
            self.state.update(cx, |state, cx| state.try_column_section(id, false, to.clone(), cx));
        if set.is_ok() {
            self.filter_row.set.insert(id.clone(), to);
        }
    }

    /// Moves a yes-or-no column's switch on: any, yes, no, any.
    pub(crate) fn filter_switch(&mut self, id: &ColumnId, cx: &mut Context<Self>) {
        let next = match self.row_condition(id, cx) {
            Some(Condition::Equals(Value::Bool(true))) => {
                Some(Condition::Equals(Value::Bool(false)))
            }
            Some(Condition::Equals(Value::Bool(false))) => None,
            _ => Some(Condition::Equals(Value::Bool(true))),
        };
        self.set_row_filter(id, next, cx);
    }

    /// Picks a choice column's label in its list, by index, or `None`
    /// for any.
    pub(crate) fn filter_choice(&mut self, id: &ColumnId, at: Option<u32>, cx: &mut Context<Self>) {
        let Some(spec) = self.state.read(cx).table().specs().iter().find(|s| s.id == *id).cloned()
        else {
            return;
        };
        let text = at.and_then(|at| spec.choices.get(at as usize).cloned()).unwrap_or_default();
        self.row_read(id, &text, cx);
    }

    /// The label a choice column's list shows: the label picked, or
    /// "Any".
    pub(crate) fn choice_shown(&self, spec: &ColumnSpec, cx: &ui::App) -> String {
        match self.row_condition(&spec.id, cx) {
            Some(Condition::IsEmpty) => "Empty".into(),
            Some(Condition::IsNotEmpty) => "Not empty".into(),
            Some(_) => self.row_text(spec, cx),
            None => "Any".into(),
        }
    }

    /// Changes the operator of a column's control and sets the column's
    /// condition again from what the control holds.
    pub(crate) fn choose_operator(
        &mut self,
        id: &ColumnId,
        kind: ConditionKind,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(spec) = self.state.read(cx).table().specs().iter().find(|s| s.id == *id).cloned()
        else {
            return false;
        };
        if !self.operators_of(&spec, cx).contains(&kind) {
            return false;
        }
        let text = self.row_text(&spec, cx);
        self.state.update(cx, |state, _| state.filter_row_kinds.insert(id.clone(), kind));
        self.row_read(id, &text, cx);
        cx.notify();
        true
    }

    /// Empties a control whose condition was changed elsewhere, as from
    /// the column's menu or by clearing every filter.
    pub(crate) fn follow_row_filters(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let stale: Vec<ColumnId> = (self.filter_row.set.iter())
            .filter(|(id, set)| self.row_condition(id, cx) != **set)
            .map(|(id, _)| id.clone())
            .collect();
        for id in stale {
            self.filter_row.set.remove(&id);
            // An operator that takes no value set the condition alone:
            // with it gone, the control tests by its first again.
            self.state.update(cx, |state, _| {
                if state.filter_row_kinds.get(&id).is_some_and(|kind| takes_none(*kind)) {
                    state.filter_row_kinds.remove(&id);
                }
            });
            if let Some(field) = self.filter_row.fields.get(&id) {
                field.update(cx, |field, cx| field.set_value("", window, cx));
            }
            if let Some(picker) = self.filter_row.dates.get(&id) {
                picker.update(cx, |picker, cx| picker.set_date(Date::Single(None), window, cx));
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
