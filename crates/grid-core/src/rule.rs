// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a column accepts beyond its type: rules checked when a user
//! sets a cell.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use crate::{ColumnId, ColumnSpec, Edit, Value, compare};

/// One rule on a column's values.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Rule {
    /// The cell may not be left empty: not null, and not empty text.
    Required,
    /// No smaller than this, in the column's sort order.
    AtLeast(Value),
    /// No larger than this, in the column's sort order.
    AtMost(Value),
    /// Text of at most this many characters.
    MaxChars(usize),
}

impl Rule {
    /// Whether a value keeps the rule. An empty cell keeps every rule
    /// but [`Rule::Required`].
    pub fn allows(&self, value: &Value) -> bool {
        let empty = value.is_null() || value.as_str() == Some("");
        match self {
            Self::Required => !empty,
            _ if value.is_null() => true,
            Self::AtLeast(bound) => compare(value, bound) != Ordering::Less,
            Self::AtMost(bound) => compare(value, bound) != Ordering::Greater,
            Self::MaxChars(most) => value.as_str().is_none_or(|text| text.chars().count() <= *most),
        }
    }
}

/// A value a column's rule refused.
#[derive(Clone, Debug, PartialEq)]
pub struct Invalid {
    /// The column.
    pub column: ColumnId,
    /// The rule the value broke.
    pub rule: Rule,
    /// The value refused.
    pub value: Value,
}

/// Checks a value against a column's rules, in their order.
pub fn validate(spec: &ColumnSpec, value: &Value) -> Result<(), Box<Invalid>> {
    match spec.rules.iter().find(|rule| !rule.allows(value)) {
        Some(rule) => Err(Box::new(Invalid {
            column: spec.id.clone(),
            rule: rule.clone(),
            value: value.clone(),
        })),
        None => Ok(()),
    }
}

/// Checks the values a batch of edits writes against the columns'
/// rules. A cell set is checked against every rule. A new row starts
/// with empty cells, so its values are checked against every rule but
/// [`Rule::Required`]. Rows put back and moved are not checked: undo
/// restores what was there.
pub fn validate_edits(specs: &[ColumnSpec], edits: &[Edit]) -> Result<(), Box<Invalid>> {
    for edit in edits {
        match edit {
            Edit::SetCell { column, value, .. } => {
                if let Some(spec) = specs.iter().find(|spec| spec.id == *column) {
                    validate(spec, value)?;
                }
            }
            Edit::InsertRow { values, .. } => {
                for (spec, value) in specs.iter().zip(values) {
                    if !value.is_null() {
                        validate(spec, value)?;
                    }
                }
            }
            Edit::DeleteRow { .. }
            | Edit::RestoreRow { .. }
            | Edit::MoveRow { .. }
            | Edit::RenameColumn { .. }
            | Edit::AddColumn { .. }
            | Edit::DeleteColumn { .. }
            | Edit::MoveColumn { .. }
            | Edit::RetypeColumn { .. } => {}
        }
    }
    Ok(())
}
