// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the editors by type offer, with no drawing: the choices that
//! match what was typed, and dates stepped by days and months and laid
//! out by month for a date picker. Every answer is editor text, which
//! [`parse_value`] reads, so a picked value goes through the same
//! parsing and rules as a typed one.

use grid_core::{ColumnSpec, ColumnType, Value, fold};

use crate::choice_text::{decode, encode, parts};
use crate::date::{MICROS_PER_DAY, date_from_days, datetime_from_micros, days_from_date};
use crate::text::{choice, format_value, parse_value};

/// The part of an editor's text a choice list matches: all of it in a
/// choice column, the text after the last `;` in a column of several
/// choices. Spaces around it are left out.
pub fn choice_needle(ty: ColumnType, text: &str) -> &str {
    match ty {
        ColumnType::Choices => parts(text).last().unwrap_or(text).trim(),
        _ => text.trim(),
    }
}

/// The choices a choice editor lists for its text, best first: those
/// whose label is the typed text, then those that start with it, then
/// those that hold it, each in the column's order. Case and accents
/// are ignored. Nothing typed lists every choice. In a column of
/// several choices the ones already named before the last `;` are
/// left out.
pub fn matching_choices(spec: &ColumnSpec, text: &str) -> Vec<u32> {
    let mut fields = match spec.ty {
        ColumnType::Choices => parts(text).collect::<Vec<_>>(),
        _ => vec![text],
    };
    let last = fields.pop().unwrap_or_default();
    let raw = match spec.ty {
        ColumnType::Choices => decode(last),
        _ => last.into(),
    };
    let needle = fold(raw.trim());
    let taken: Vec<u32> = fields.iter().filter_map(|part| choice(spec, &decode(part))).collect();
    let mut ranked: Vec<(u8, u32)> = spec
        .choices
        .iter()
        .enumerate()
        .filter_map(|(index, label)| {
            let index = u32::try_from(index).ok()?;
            if taken.contains(&index) {
                return None;
            }
            if label == raw.as_ref() {
                return Some((0, index));
            }
            let label = fold(label.trim());
            let rank = if label == needle {
                1
            } else if label.starts_with(&needle) {
                2
            } else if label.contains(&needle) {
                3
            } else {
                return None;
            };
            Some((rank, index))
        })
        .collect();
    ranked.sort_by_key(|(rank, _)| *rank);
    ranked.into_iter().map(|(_, index)| index).collect()
}

/// The editor's text with a choice picked: the choice's label in a
/// choice column; in a column of several, the text before the last
/// `;` kept and the label in place of what follows it. Empty parts
/// are dropped. A choice the column does not have leaves the text as
/// it was.
pub fn with_choice(spec: &ColumnSpec, text: &str, choice: u32) -> String {
    let Some(label) = spec.choices.get(choice as usize) else { return text.to_owned() };
    if spec.ty != ColumnType::Choices {
        return label.clone();
    }
    let mut parts: Vec<&str> = parts(text).collect();
    parts.pop();
    parts.retain(|part| !part.trim().is_empty());
    let encoded = encode(label);
    parts.push(&encoded);
    parts.join(";")
}

/// The day an editor's text names, in a date or date-time column.
pub fn edited_day(spec: &ColumnSpec, text: &str) -> Option<i32> {
    match parse_value(text, spec).ok()? {
        Value::Date(day) => Some(day),
        Value::DateTime(micros) => Some(datetime_from_micros(micros).0),
        _ => None,
    }
}

/// The editor's text set to another day. A date-time keeps the time of
/// day its text had, or midnight. `None` outside a date or date-time
/// column, or for a day out of the calendar's range.
pub fn with_day(spec: &ColumnSpec, text: &str, day: i32) -> Option<String> {
    let (year, _, _) = date_from_days(day);
    if !(-9999..=9999).contains(&year) {
        return None;
    }
    let value = match spec.ty {
        ColumnType::Date => Value::Date(day),
        ColumnType::DateTime => {
            let time = match parse_value(text, spec) {
                Ok(Value::DateTime(micros)) => datetime_from_micros(micros).1,
                _ => 0,
            };
            Value::DateTime(i64::from(day).checked_mul(MICROS_PER_DAY)?.checked_add(time)?)
        }
        _ => return None,
    };
    Some(format_value(&value, spec))
}

/// A day moved by whole months, its day of the month cut to the last
/// day of a shorter month. `None` past the calendar's range.
pub fn add_months(day: i32, months: i32) -> Option<i32> {
    let (year, month, date) = date_from_days(day);
    let index = i64::from(year) * 12 + i64::from(month) - 1 + i64::from(months);
    let year = i32::try_from(index.div_euclid(12)).ok()?;
    let month = index.rem_euclid(12) as u32 + 1;
    (28..=date.max(28)).rev().find_map(|last| days_from_date(year, month, date.min(last)))
}

/// The editor's text moved by days and then months. Text that names
/// no day starts from `today`. `None` outside a date or date-time
/// column, or past the calendar's range.
pub fn step_date(
    spec: &ColumnSpec,
    text: &str,
    days: i32,
    months: i32,
    today: i32,
) -> Option<String> {
    let from = edited_day(spec, text).unwrap_or(today);
    let day = add_months(from.checked_add(days)?, months)?;
    with_day(spec, text, day)
}

/// The day of the week of a day count, 0 for Monday through 6 for
/// Sunday. The first of January 1970 was a Thursday.
pub fn weekday(day: i32) -> u8 {
    (i64::from(day) + 3).rem_euclid(7) as u8
}

/// One month laid out as a date picker shows it: six weeks of seven
/// days, beginning on the week's first day, so the days before and
/// after the month fill the first and last weeks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonthGrid {
    /// The month's year.
    pub year: i32,
    /// The month, 1 for January.
    pub month: u32,
    /// The day count of the first cell, top left.
    pub first: i32,
}

impl MonthGrid {
    /// Weeks shown, so that every month takes the same height.
    pub const WEEKS: usize = 6;

    /// The month that holds `day`, its weeks starting on `week_start`
    /// (0 for Monday through 6 for Sunday).
    pub fn of(day: i32, week_start: u8) -> Self {
        let (year, month, _) = date_from_days(day);
        let start = days_from_date(year, month, 1).unwrap_or(day);
        let back = (i32::from(weekday(start)) - i32::from(week_start % 7)).rem_euclid(7);
        Self { year, month, first: start.saturating_sub(back) }
    }

    /// The day count of a cell, by week and place in the week. At the
    /// ends of the day count's range the last cells repeat its end.
    pub fn day(&self, week: usize, place: usize) -> i32 {
        self.first.saturating_add((week.min(Self::WEEKS - 1) * 7 + place.min(6)) as i32)
    }

    /// Whether a day falls in this month rather than beside it.
    pub fn holds(&self, day: i32) -> bool {
        let (year, month, _) = date_from_days(day);
        (year, month) == (self.year, self.month)
    }

    /// The month's name and year, as "December 2026". A month outside
    /// 1 to 12 has no name, so only the year is given.
    pub fn title(&self) -> String {
        const NAMES: [&str; 12] = [
            "January",
            "February",
            "March",
            "April",
            "May",
            "June",
            "July",
            "August",
            "September",
            "October",
            "November",
            "December",
        ];
        match (self.month as usize).checked_sub(1).and_then(|index| NAMES.get(index)) {
            Some(name) => format!("{name} {}", self.year),
            None => self.year.to_string(),
        }
    }

    /// Short names of the days of the week, from the week's first day.
    pub fn weekdays(week_start: u8) -> [&'static str; 7] {
        const NAMES: [&str; 7] = ["Mo", "Tu", "We", "Th", "Fr", "Sa", "Su"];
        std::array::from_fn(|place| NAMES[(place + usize::from(week_start % 7)) % 7])
    }
}
