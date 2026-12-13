// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Column filters: the conditions a column's filter menu offers,
//! chosen by the column's type, and how each becomes a `Filter`.
//!
//! A condition is plain data. Turning it into a filter needs the
//! column's declaration and, for relative dates, the view's day, time
//! zone and week start, passed in so the result never depends on a
//! clock.

use serde::{Deserialize, Serialize};

use crate::{ColumnId, ColumnSpec, ColumnType, Compare, Filter, SourceError, Value};

/// A span of days relative to the view's today.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum DatePreset {
    /// Today.
    Today,
    /// The day before today.
    Yesterday,
    /// The day after today.
    Tomorrow,
    /// The week holding today, from the context's week start.
    ThisWeek,
    /// The week before this one.
    LastWeek,
    /// The week after this one.
    NextWeek,
    /// The calendar month holding today.
    ThisMonth,
    /// The month before this one.
    LastMonth,
    /// The month after this one.
    NextMonth,
    /// The calendar year holding today.
    ThisYear,
    /// The year before this one.
    LastYear,
    /// The year after this one.
    NextYear,
    /// The given number of days up to and including today.
    LastDays(u16),
    /// The given number of days from today on.
    NextDays(u16),
}

/// One condition of a column filter. Values are of the column's type.
/// `NotEquals` and `NotContains` keep empty cells: a cell that holds
/// nothing does not hold the value.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Condition {
    /// Equal to the value.
    Equals(Value),
    /// Not equal to the value.
    NotEquals(Value),
    /// Less than the value.
    Less(Value),
    /// At most the value.
    AtMost(Value),
    /// Greater than the value.
    Greater(Value),
    /// At least the value.
    AtLeast(Value),
    /// Both ends included.
    Between(Value, Value),
    /// Text containing this, ignoring case and accents.
    Contains(String),
    /// Text not containing this, ignoring case and accents.
    NotContains(String),
    /// Text starting with this, ignoring case and accents.
    StartsWith(String),
    /// Null, and for text the empty string too.
    IsEmpty,
    /// Anything `IsEmpty` does not keep.
    IsNotEmpty,
    /// A checklist of values; a null in it selects the empty cells.
    InSet(Vec<Value>),
    /// A checklist given by the values left out: every row but those
    /// with one of these. A null in it leaves out the empty cells. A
    /// value the list never named is kept.
    NotInSet(Vec<Value>),
    /// Dates, or date-times in the view's zone, within a span.
    Within(DatePreset),
}

/// A condition without its operands, for listing what a menu offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ConditionKind {
    /// [`Condition::Equals`].
    Equals,
    /// [`Condition::NotEquals`].
    NotEquals,
    /// [`Condition::Less`].
    Less,
    /// [`Condition::AtMost`].
    AtMost,
    /// [`Condition::Greater`].
    Greater,
    /// [`Condition::AtLeast`].
    AtLeast,
    /// [`Condition::Between`].
    Between,
    /// [`Condition::Contains`].
    Contains,
    /// [`Condition::NotContains`].
    NotContains,
    /// [`Condition::StartsWith`].
    StartsWith,
    /// [`Condition::IsEmpty`].
    IsEmpty,
    /// [`Condition::IsNotEmpty`].
    IsNotEmpty,
    /// A checklist: the values kept (`Condition::InSet`) or the values
    /// left out (`Condition::NotInSet`).
    InSet,
    /// [`Condition::Within`].
    Within,
}

impl Condition {
    /// The condition without its operands.
    pub fn kind(&self) -> ConditionKind {
        match self {
            Self::Equals(_) => ConditionKind::Equals,
            Self::NotEquals(_) => ConditionKind::NotEquals,
            Self::Less(_) => ConditionKind::Less,
            Self::AtMost(_) => ConditionKind::AtMost,
            Self::Greater(_) => ConditionKind::Greater,
            Self::AtLeast(_) => ConditionKind::AtLeast,
            Self::Between(..) => ConditionKind::Between,
            Self::Contains(_) => ConditionKind::Contains,
            Self::NotContains(_) => ConditionKind::NotContains,
            Self::StartsWith(_) => ConditionKind::StartsWith,
            Self::IsEmpty => ConditionKind::IsEmpty,
            Self::IsNotEmpty => ConditionKind::IsNotEmpty,
            Self::InSet(_) | Self::NotInSet(_) => ConditionKind::InSet,
            Self::Within(_) => ConditionKind::Within,
        }
    }

    /// The most levels the filter this condition stands for can nest,
    /// on any column type, a single test being one. A filter tree
    /// counts a rule this deep, so a tree within the depth limit
    /// always builds a filter within it.
    pub fn depth(&self) -> usize {
        match self {
            Self::Equals(_)
            | Self::Less(_)
            | Self::AtMost(_)
            | Self::Greater(_)
            | Self::AtLeast(_)
            | Self::Contains(_)
            | Self::StartsWith(_) => 1,
            // A test under "not", two tests under "all", or for text
            // "null or blank".
            Self::NotEquals(_)
            | Self::NotContains(_)
            | Self::Between(..)
            | Self::Within(_)
            | Self::IsEmpty => 2,
            // "Not" over "null or blank"; the set beside "null or blank".
            Self::IsNotEmpty | Self::InSet(_) => 3,
            // "Not" over the set beside "null or blank".
            Self::NotInSet(_) => 4,
        }
    }
}

/// The conditions a column of this type offers, in menu order.
pub fn conditions_for(ty: ColumnType) -> &'static [ConditionKind] {
    use ConditionKind::*;
    match ty {
        ColumnType::Text => {
            &[Contains, NotContains, StartsWith, Equals, NotEquals, InSet, IsEmpty, IsNotEmpty]
        }
        ColumnType::Int | ColumnType::Float | ColumnType::Decimal | ColumnType::Duration => &[
            Equals, NotEquals, Less, AtMost, Greater, AtLeast, Between, InSet, IsEmpty, IsNotEmpty,
        ],
        ColumnType::Date => {
            &[Within, Equals, NotEquals, Less, AtMost, Greater, AtLeast, Between, InSet, IsEmpty]
        }
        ColumnType::DateTime => &[Within, Less, AtMost, Greater, AtLeast, Between, IsEmpty],
        ColumnType::Bool | ColumnType::Choice | ColumnType::Ref => {
            &[Equals, NotEquals, InSet, IsEmpty, IsNotEmpty]
        }
        ColumnType::Choices | ColumnType::Json | ColumnType::Bytes | ColumnType::Custom => {
            &[IsEmpty, IsNotEmpty]
        }
    }
}

/// What relative conditions are measured from: the view's today, its
/// time zone as an offset from UTC, and the first day of its week.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct FilterContext {
    /// Days since 1970-01-01, in the view's zone.
    pub today: i32,
    /// Minutes east of UTC.
    pub utc_offset_minutes: i32,
    /// 0 for Monday through 6 for Sunday.
    pub week_start: u8,
}

/// A condition on one column, as a column's filter menu sets it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColumnFilter {
    /// The column.
    pub column: ColumnId,
    /// What its cells must meet.
    pub condition: Condition,
}

impl ColumnFilter {
    /// A condition on the column named `column`.
    pub fn new(column: &str, condition: Condition) -> Self {
        Self { column: ColumnId::new(column), condition }
    }

    /// The filter this condition stands for on the given column. A
    /// condition the column's type does not offer, or a value of
    /// another type, is refused.
    pub fn to_filter(
        &self,
        spec: &ColumnSpec,
        context: &FilterContext,
    ) -> Result<Filter, SourceError> {
        let wrong = || SourceError::WrongType(spec.id.clone());
        if spec.id != self.column {
            return Err(SourceError::UnknownColumn);
        }
        if !conditions_for(spec.ty).contains(&self.condition.kind()) {
            return Err(SourceError::Unsupported("this condition on this column type"));
        }
        let typed = |value: &Value| {
            if !value.is_null() && spec.ty.accepts(value) {
                Ok(value.clone())
            } else {
                Err(wrong())
            }
        };
        let column = || self.column.clone();
        let is = |compare, value: &Value| -> Result<Filter, SourceError> {
            Ok(Filter::Is { column: column(), compare, value: typed(value)? })
        };
        let text = |compare, needle: &str| Filter::Is {
            column: column(),
            compare,
            value: Value::text(needle),
        };
        let not = |filter: Filter| Filter::Not(Box::new(filter));
        let empty = || match spec.ty {
            ColumnType::Text => {
                Filter::Any(vec![Filter::IsNull { column: column() }, text(Compare::Eq, "")])
            }
            _ => Filter::IsNull { column: column() },
        };
        Ok(match &self.condition {
            Condition::Equals(value) => is(Compare::Eq, value)?,
            Condition::NotEquals(value) => not(is(Compare::Eq, value)?),
            Condition::Less(value) => is(Compare::Lt, value)?,
            Condition::AtMost(value) => is(Compare::Le, value)?,
            Condition::Greater(value) => is(Compare::Gt, value)?,
            Condition::AtLeast(value) => is(Compare::Ge, value)?,
            Condition::Between(low, high) => {
                Filter::All(vec![is(Compare::Ge, low)?, is(Compare::Le, high)?])
            }
            Condition::Contains(needle) => text(Compare::Contains, needle),
            Condition::NotContains(needle) => not(text(Compare::Contains, needle)),
            Condition::StartsWith(needle) => text(Compare::StartsWith, needle),
            Condition::IsEmpty => empty(),
            Condition::IsNotEmpty => not(empty()),
            Condition::InSet(values) | Condition::NotInSet(values) => {
                let mut wanted = Vec::with_capacity(values.len());
                let mut nulls = false;
                for value in values {
                    if value.is_null() {
                        nulls = true;
                    } else {
                        wanted.push(typed(value)?);
                    }
                }
                let set = Filter::OneOf { column: column(), values: wanted };
                let set = if nulls { Filter::Any(vec![set, empty()]) } else { set };
                match self.condition {
                    Condition::NotInSet(_) => not(set),
                    _ => set,
                }
            }
            Condition::Within(preset) => {
                let (start, end) = span(*preset, context);
                let (low, high) = match spec.ty {
                    ColumnType::Date => (Value::Date(start), Value::Date(end)),
                    _ => {
                        let offset = i64::from(context.utc_offset_minutes) * 60_000_000;
                        let micros = |day: i32| {
                            let utc = i128::from(day) * 86_400_000_000 - i128::from(offset);
                            Value::DateTime(utc.clamp(i64::MIN.into(), i64::MAX.into()) as i64)
                        };
                        (micros(start), micros(end))
                    }
                };
                Filter::All(vec![
                    Filter::Is { column: column(), compare: Compare::Ge, value: low },
                    Filter::Is { column: column(), compare: Compare::Lt, value: high },
                ])
            }
        })
    }
}

/// The days a preset covers, as a half-open range `[start, end)`.
pub fn span(preset: DatePreset, context: &FilterContext) -> (i32, i32) {
    let today = i64::from(context.today);
    let day = |offset: i64| (today + offset).clamp(i32::MIN.into(), i32::MAX.into()) as i32;
    // 1970-01-01 was a Thursday: weekday 3 counting Monday as 0.
    let weekday = (today + 3).rem_euclid(7);
    let week = -(weekday - i64::from(context.week_start % 7)).rem_euclid(7);
    let (year, month, _) = civil(today);
    let month_start = |by: i64| {
        let index = year * 12 + i64::from(month) - 1 + by;
        let start = days(index.div_euclid(12), index.rem_euclid(12) as u32 + 1);
        (start - today).clamp(i32::MIN.into(), i32::MAX.into())
    };
    let year_start = |by: i64| (days(year + by, 1) - today).clamp(i32::MIN.into(), i32::MAX.into());
    let (from, to) = match preset {
        DatePreset::Today => (0, 1),
        DatePreset::Yesterday => (-1, 0),
        DatePreset::Tomorrow => (1, 2),
        DatePreset::ThisWeek => (week, week + 7),
        DatePreset::LastWeek => (week - 7, week),
        DatePreset::NextWeek => (week + 7, week + 14),
        DatePreset::ThisMonth => (month_start(0), month_start(1)),
        DatePreset::LastMonth => (month_start(-1), month_start(0)),
        DatePreset::NextMonth => (month_start(1), month_start(2)),
        DatePreset::ThisYear => (year_start(0), year_start(1)),
        DatePreset::LastYear => (year_start(-1), year_start(0)),
        DatePreset::NextYear => (year_start(1), year_start(2)),
        DatePreset::LastDays(n) => (1 - i64::from(n), 1),
        DatePreset::NextDays(n) => (0, i64::from(n)),
    };
    (day(from), day(to))
}

/// The year, month and day of a day count (proleptic Gregorian).
fn civil(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(month <= 2), month, day)
}

/// The day count of the first of a month.
fn days(year: i64, month: u32) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let yoe = year.rem_euclid(400);
    let mp = i64::from((month + 9) % 12);
    let doy = (153 * mp + 2) / 5;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

impl Filter {
    /// Whether every test in the expression is on the given column.
    pub fn only_on(&self, id: &ColumnId) -> bool {
        match self {
            Self::All(parts) | Self::Any(parts) => parts.iter().all(|part| part.only_on(id)),
            Self::Not(inner) => inner.only_on(id),
            Self::Is { column, .. }
            | Self::OneOf { column, .. }
            | Self::IsNull { column }
            | Self::Named { column, .. } => column == id,
            Self::Rows { .. } => false,
        }
    }

    /// Adds the columns the expression tests to `out`, each once, in
    /// the order they first appear.
    pub fn columns(&self, out: &mut Vec<ColumnId>) {
        match self {
            Self::All(parts) | Self::Any(parts) => parts.iter().for_each(|part| part.columns(out)),
            Self::Not(inner) => inner.columns(out),
            Self::Is { column, .. }
            | Self::OneOf { column, .. }
            | Self::IsNull { column }
            | Self::Named { column, .. } => {
                if !out.contains(column) {
                    out.push(column.clone());
                }
            }
            Self::Rows { .. } => {}
        }
    }

    /// The expression with the given column's own conditions taken
    /// out: the parts joined by "all", at any depth, that test only
    /// that column. A part that mixes it with other columns, such as
    /// an "any" over two columns, stays whole. `None` when nothing is
    /// left.
    pub fn without(&self, id: &ColumnId) -> Option<Filter> {
        match self {
            _ if self.only_on(id) => None,
            Self::All(parts) => {
                Some(Self::All(parts.iter().filter_map(|p| p.without(id)).collect()))
            }
            other => Some(other.clone()),
        }
    }
}
