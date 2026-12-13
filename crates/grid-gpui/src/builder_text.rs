// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Text tests the filter builder offers beyond the column menus'
//! conditions: ends with, equals ignoring case, is null, and a "match
//! case" option on contains, does not contain, starts with and ends
//! with. Such a rule is set as a filter given whole
//! ([`FilterTree::Filter`]), and the builder reads it back as the rule
//! it was.

use grid_core::{
    ColumnFilter, ColumnId, ColumnSpec, Compare, Condition, ConditionKind, Filter, Value,
    conditions_for,
};
use ui::{Context, Window};

use crate::builder::Draft;
use crate::view::GridView;

/// A text test the filter builder offers that a column's menu does
/// not.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum TextTest {
    /// Text ending with the value, ignoring case and accents unless
    /// the rule matches case.
    EndsWith,
    /// Text equal to the value, ignoring case and accents: "zurich"
    /// equals "Zürich". The menus' "Equals" is exact.
    EqualsIgnoringCase,
    /// Only a cell with no value; empty text is not null. The menus'
    /// "Is empty" keeps both.
    IsNull,
}

/// The text tests, in the order the builder lists them.
pub(crate) const TEXT_TESTS: &[TextTest] =
    &[TextTest::EndsWith, TextTest::EqualsIgnoringCase, TextTest::IsNull];

pub(crate) fn text_label(test: TextTest) -> &'static str {
    match test {
        TextTest::EndsWith => "Ends with",
        TextTest::EqualsIgnoringCase => "Equals, any case",
        TextTest::IsNull => "Is null",
    }
}

/// Whether a column offers the text tests: a column whose menu offers
/// "Contains".
pub(crate) fn offers_text(spec: &ColumnSpec) -> bool {
    conditions_for(spec.ty).contains(&ConditionKind::Contains)
}

/// Whether a rule of this kind, or this text test, can match case.
pub(crate) fn can_match_case(kind: ConditionKind, text: Option<TextTest>) -> bool {
    match text {
        Some(test) => test == TextTest::EndsWith,
        None => {
            matches!(kind, ConditionKind::Contains | ConditionKind::NotContains)
                || kind == ConditionKind::StartsWith
        }
    }
}

/// The kind a text test's rule keeps beside it: one of as many values.
pub(crate) fn kind_for(test: TextTest) -> ConditionKind {
    match test {
        TextTest::IsNull => ConditionKind::IsEmpty,
        _ => ConditionKind::Contains,
    }
}

/// The filter a rule stands for when a condition cannot say it: a text
/// test, or a match-case option set. `None` when a condition says it.
pub(crate) fn text_filter(
    column: &ColumnId,
    kind: ConditionKind,
    text: Option<TextTest>,
    exact: bool,
    needle: &str,
) -> Option<Filter> {
    let is = |compare| Filter::Is { column: column.clone(), compare, value: Value::text(needle) };
    Some(match (text, exact) {
        (Some(TextTest::IsNull), _) => Filter::IsNull { column: column.clone() },
        (Some(TextTest::EqualsIgnoringCase), _) => is(Compare::EqIgnoringCase),
        (Some(TextTest::EndsWith), false) => is(Compare::EndsWith),
        (Some(TextTest::EndsWith), true) => is(Compare::EndsWithExact),
        (None, true) => match kind {
            ConditionKind::Contains => is(Compare::ContainsExact),
            ConditionKind::NotContains => Filter::Not(Box::new(is(Compare::ContainsExact))),
            ConditionKind::StartsWith => is(Compare::StartsWithExact),
            _ => return None,
        },
        _ => return None,
    })
}

/// A filter given whole that [`text_filter`] makes, read back: its
/// column, its condition (for the kind and value), its text test and
/// whether it matches case.
pub(crate) fn read_text(filter: &Filter) -> Option<(ColumnFilter, Option<TextTest>, bool)> {
    let (column, condition, test, exact) = match filter {
        Filter::IsNull { column } => (column, Condition::IsEmpty, Some(TextTest::IsNull), false),
        Filter::Is { column, compare, value: Value::Text(needle) } => {
            let needle = needle.to_string();
            let (test, exact) = match compare {
                Compare::EqIgnoringCase => (Some(TextTest::EqualsIgnoringCase), false),
                Compare::EndsWith => (Some(TextTest::EndsWith), false),
                Compare::EndsWithExact => (Some(TextTest::EndsWith), true),
                Compare::ContainsExact => (None, true),
                Compare::StartsWithExact => {
                    let condition = Condition::StartsWith(needle);
                    return Some((ColumnFilter { column: column.clone(), condition }, None, true));
                }
                _ => return None,
            };
            (column, Condition::Contains(needle), test, exact)
        }
        Filter::Not(inner) => match &**inner {
            Filter::Is { column, compare: Compare::ContainsExact, value: Value::Text(needle) } => {
                (column, Condition::NotContains(needle.to_string()), None, true)
            }
            _ => return None,
        },
        _ => return None,
    };
    Some((ColumnFilter { column: column.clone(), condition }, test, exact))
}

impl GridView {
    /// The draft of a filter given whole that the builder made, or
    /// `None` for another filter, which is kept as it is.
    pub(crate) fn text_draft(
        &self,
        filter: &Filter,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Draft> {
        let (rule, text, exact) = read_text(filter)?;
        let specs = self.state.read(cx).table().specs();
        if !specs.iter().any(|spec| spec.id == rule.column && offers_text(spec)) {
            return None;
        }
        let mut draft = self.rule_draft(Some(&rule), window, cx)?;
        draft.text = text;
        draft.exact = exact;
        Some(Draft::Rule(draft))
    }

    /// Sets the condition at `path` to a text test. A column that does
    /// not offer text tests keeps its kind.
    pub fn builder_set_text_test(
        &mut self,
        path: &[usize],
        test: TextTest,
        cx: &mut Context<Self>,
    ) {
        let specs = self.state.read(cx).table().specs().to_vec();
        self.with_draft(path, cx, |draft| {
            if let Draft::Rule(rule) = draft
                && specs.iter().any(|spec| spec.id == rule.column && offers_text(spec))
            {
                rule.text = Some(test);
                rule.named = None;
                rule.kind = kind_for(test);
                rule.kept = None;
                rule.exact &= can_match_case(rule.kind, rule.text);
            }
        });
    }

    /// Whether the condition at `path` matches case and accents, where
    /// its kind can.
    pub fn builder_set_match_case(&mut self, path: &[usize], exact: bool, cx: &mut Context<Self>) {
        self.with_draft(path, cx, |draft| {
            if let Draft::Rule(rule) = draft {
                rule.exact = exact && can_match_case(rule.kind, rule.text);
            }
        });
    }
}
