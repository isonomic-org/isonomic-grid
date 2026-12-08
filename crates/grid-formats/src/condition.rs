// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The text typed into a filter menu's fields, read as a condition of
//! the column's type, and a condition's operands written back as text
//! for the fields to start from.

use grid_core::{ColumnSpec, Condition, ConditionKind, Value};

use crate::text::{ParseError, format_value, parse_value};

/// How many text operands a condition of this kind takes: none for the
/// empty tests, two for a range, one otherwise. A checklist and a span
/// of days are chosen, not typed, so they take none either.
pub fn operand_count(kind: ConditionKind) -> usize {
    match kind {
        ConditionKind::Between => 2,
        ConditionKind::IsEmpty
        | ConditionKind::IsNotEmpty
        | ConditionKind::InSet
        | ConditionKind::Within => 0,
        _ => 1,
    }
}

/// Reads the operands typed for a condition of `kind` on a column
/// declared by `spec`. `Ok(None)` while an operand the kind needs is
/// still blank, and for a checklist or a span of days, which are not
/// typed. Text tests take the text as typed; every other value is read
/// as the column's type, and text that does not read is an error.
pub fn parse_condition(
    kind: ConditionKind,
    first: &str,
    second: &str,
    spec: &ColumnSpec,
) -> Result<Option<Condition>, ParseError> {
    let value = |text: &str| -> Result<Option<Value>, ParseError> {
        if text.trim().is_empty() {
            return Ok(None);
        }
        Ok(Some(parse_value(text, spec)?).filter(|value| !value.is_null()))
    };
    let needle = || Some(first.to_owned()).filter(|text| !text.is_empty());
    Ok(match kind {
        ConditionKind::Equals => value(first)?.map(Condition::Equals),
        ConditionKind::NotEquals => value(first)?.map(Condition::NotEquals),
        ConditionKind::Less => value(first)?.map(Condition::Less),
        ConditionKind::AtMost => value(first)?.map(Condition::AtMost),
        ConditionKind::Greater => value(first)?.map(Condition::Greater),
        ConditionKind::AtLeast => value(first)?.map(Condition::AtLeast),
        ConditionKind::Between => {
            let (low, high) = (value(first)?, value(second)?);
            low.zip(high).map(|(low, high)| Condition::Between(low, high))
        }
        ConditionKind::Contains => needle().map(Condition::Contains),
        ConditionKind::NotContains => needle().map(Condition::NotContains),
        ConditionKind::StartsWith => needle().map(Condition::StartsWith),
        ConditionKind::IsEmpty => Some(Condition::IsEmpty),
        ConditionKind::IsNotEmpty => Some(Condition::IsNotEmpty),
        ConditionKind::InSet | ConditionKind::Within => None,
    })
}

/// The text of a condition's typed operands, which [`parse_condition`]
/// reads back to the same condition. Blank where the kind takes none.
pub fn condition_operands(condition: &Condition, spec: &ColumnSpec) -> (String, String) {
    let text = |value: &Value| format_value(value, spec);
    match condition {
        Condition::Equals(value)
        | Condition::NotEquals(value)
        | Condition::Less(value)
        | Condition::AtMost(value)
        | Condition::Greater(value)
        | Condition::AtLeast(value) => (text(value), String::new()),
        Condition::Between(low, high) => (text(low), text(high)),
        Condition::Contains(needle)
        | Condition::NotContains(needle)
        | Condition::StartsWith(needle) => (needle.clone(), String::new()),
        Condition::IsEmpty
        | Condition::IsNotEmpty
        | Condition::InSet(_)
        | Condition::NotInSet(_)
        | Condition::Within(_) => (String::new(), String::new()),
    }
}
