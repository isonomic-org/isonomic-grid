// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The operators of the filter row's controls, and what a host reads
//! and sets of the row.

use grid_core::{ConditionKind, Value};
use ui::component::calendar::Date;
use ui::{Context, Window};

use crate::filter_row::{Control, MOST_FILTER_CHARS};
use crate::view::GridView;

/// The operators a filter row control may take, in the order offered:
/// those that test one value, then the two that take none.
const OPERATORS: [ConditionKind; 11] = [
    ConditionKind::Contains,
    ConditionKind::NotContains,
    ConditionKind::StartsWith,
    ConditionKind::Equals,
    ConditionKind::NotEquals,
    ConditionKind::Less,
    ConditionKind::AtMost,
    ConditionKind::Greater,
    ConditionKind::AtLeast,
    ConditionKind::IsEmpty,
    ConditionKind::IsNotEmpty,
];

/// Whether an operator takes no value.
pub(crate) fn takes_none(kind: ConditionKind) -> bool {
    matches!(kind, ConditionKind::IsEmpty | ConditionKind::IsNotEmpty)
}

/// The operators a control offers: of [`OPERATORS`], those the type
/// offers. A choice's list offers equals and does not equal and the
/// two that take no value; a switch offers none.
pub(crate) fn operators(control: Control, kinds: &[ConditionKind]) -> Vec<ConditionKind> {
    let fits = |kind: &ConditionKind| match control {
        Control::YesNo => false,
        Control::Choice => !matches!(
            kind,
            ConditionKind::Contains
                | ConditionKind::NotContains
                | ConditionKind::StartsWith
                | ConditionKind::Less
                | ConditionKind::AtMost
                | ConditionKind::Greater
                | ConditionKind::AtLeast
        ),
        _ => true,
    };
    OPERATORS.into_iter().filter(|kind| fits(kind) && kinds.contains(kind)).collect()
}

/// A date by its days since 1970-01-01, as the date picker takes it.
pub(crate) fn naive_date(days: i32) -> Option<chrono::NaiveDate> {
    let epoch = chrono::NaiveDate::from_ymd_opt(1970, 1, 1)?;
    epoch.checked_add_signed(chrono::TimeDelta::try_days(i64::from(days))?)
}

/// The short mark of an operator, on its button in the filter row.
pub(crate) fn operator_mark(kind: ConditionKind) -> &'static str {
    match kind {
        ConditionKind::Contains => "∋",
        ConditionKind::NotContains => "∌",
        ConditionKind::StartsWith => "a…",
        ConditionKind::Equals => "=",
        ConditionKind::NotEquals => "≠",
        ConditionKind::Less => "<",
        ConditionKind::AtMost => "≤",
        ConditionKind::Greater => ">",
        ConditionKind::AtLeast => "≥",
        ConditionKind::IsEmpty => "∅",
        ConditionKind::IsNotEmpty => "≠∅",
        _ => "?",
    }
}

impl GridView {
    /// What a shown column's filter control holds, once it has one: a
    /// field's text, a picked date as `2026-12-27`, a picked label.
    pub fn filter_row_text(&self, column: usize, cx: &ui::App) -> Option<String> {
        let spec = self.state.read(cx).spec(column)?.clone();
        let made = self.filter_row.fields.contains_key(&spec.id)
            || self.filter_row.dates.contains_key(&spec.id)
            || self.control_of(&spec, cx) == Some(Control::Choice);
        made.then(|| self.row_text(&spec, cx))
    }

    /// Sets what a shown column's filter control holds, as if typed or
    /// picked, and the column's condition from it: a field's text, a
    /// date read as the column reads one, a label of a choice column
    /// (empty for any). Returns whether the column has such a control
    /// and the text read.
    pub fn set_filter_row_text(
        &mut self,
        column: usize,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(spec) = self.state.read(cx).spec(column).cloned() else { return false };
        let text: String = text.chars().take(MOST_FILTER_CHARS).collect();
        match self.control_of(&spec, cx) {
            Some(Control::Contains | Control::Equals) => {
                let field = self.filter_field(&spec, window, cx);
                field.update(cx, |field, cx| field.set_value(text.clone(), window, cx));
                self.row_read(&spec.id, &text, cx);
            }
            Some(Control::Choice) => {
                let at = spec.choices.iter().position(|label| *label == text.trim());
                if at.is_none() && !text.trim().is_empty() {
                    return false;
                }
                self.filter_choice(&spec.id, at.map(|at| at as u32), cx);
            }
            Some(Control::Date) => {
                let Ok(value) = grid_formats::parse_value(text.trim(), &spec) else { return false };
                let picker = self.filter_date(&spec, window, cx);
                let date = match value {
                    Value::Date(days) => naive_date(days),
                    _ => None,
                };
                picker.update(cx, |picker, cx| picker.set_date(Date::Single(date), window, cx));
                self.row_read(&spec.id, &text, cx);
            }
            Some(Control::YesNo) | None => return false,
        }
        self.row_condition(&spec.id, cx).is_some() == !text.trim().is_empty()
    }

    /// The operator a shown column's filter control tests by, where it
    /// has a control that takes one.
    pub fn filter_row_operator(&self, column: usize, cx: &ui::App) -> Option<ConditionKind> {
        let spec = self.state.read(cx).spec(column)?;
        (!self.operators_of(spec, cx).is_empty()).then(|| self.operator_of(spec, cx))
    }

    /// The operators a shown column's filter control offers, in the
    /// order its menu lists them.
    pub fn filter_row_operators(&self, column: usize, cx: &ui::App) -> Vec<ConditionKind> {
        let Some(spec) = self.state.read(cx).spec(column) else { return Vec::new() };
        self.operators_of(spec, cx)
    }

    /// Changes the operator of a shown column's filter control, as its
    /// operator menu does, and sets the column's condition again from
    /// what the control holds. Refused (false) for an operator the
    /// control does not offer.
    pub fn set_filter_row_operator(
        &mut self,
        column: usize,
        kind: ConditionKind,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(id) = self.state.read(cx).spec(column).map(|spec| spec.id.clone()) else {
            return false;
        };
        self.choose_operator(&id, kind, cx)
    }
}
