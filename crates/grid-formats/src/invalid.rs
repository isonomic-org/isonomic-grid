// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_core::{ColumnSpec, Invalid, Rule};

use crate::format_value;

/// Says which rule a value broke, for the editor and for a refused
/// paste: "Amount must be at least 0". A bound is written in the
/// column's plain text form, as it would be typed.
pub fn describe_invalid(invalid: &Invalid, spec: &ColumnSpec) -> String {
    let title = &spec.title;
    match &invalid.rule {
        Rule::Required => format!("{title} cannot be empty"),
        Rule::AtLeast(bound) => format!("{title} must be at least {}", format_value(bound, spec)),
        Rule::AtMost(bound) => format!("{title} must be at most {}", format_value(bound, spec)),
        Rule::MaxChars(1) => format!("{title} takes at most 1 character"),
        Rule::MaxChars(most) => format!("{title} takes at most {most} characters"),
    }
}
