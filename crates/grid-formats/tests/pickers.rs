// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the editors by type offer: matching choices, picked choices,
//! stepped dates and a month laid out in weeks.

use grid_core::{ColumnSpec, ColumnType};
use grid_formats::{
    MonthGrid, add_months, days_from_date, edited_day, matching_choices, step_date, weekday,
    with_choice, with_day,
};

fn status() -> ColumnSpec {
    ColumnSpec::new("status", "Status", ColumnType::Choice)
        .choices(&["Open", "Reopened", "Closed", "Done", "Élan"])
}

fn tags() -> ColumnSpec {
    ColumnSpec::new("tags", "Tags", ColumnType::Choices).choices(&["Red", "Green", "Blue"])
}

fn day(year: i32, month: u32, date: u32) -> i32 {
    days_from_date(year, month, date).unwrap()
}

#[test]
fn choices_match_exact_then_prefix_then_within() {
    let spec = status();
    assert_eq!(matching_choices(&spec, ""), vec![0, 1, 2, 3, 4], "nothing typed lists all");
    assert_eq!(matching_choices(&spec, "open"), vec![0, 1], "exact first, then within");
    assert_eq!(matching_choices(&spec, " O "), vec![0, 1, 2, 3], "spaces are left out");
    assert_eq!(matching_choices(&spec, "d"), vec![3, 1, 2], "prefix before within");
    assert_eq!(matching_choices(&spec, "elan"), vec![4], "accents are ignored");
    assert!(matching_choices(&spec, "xyz").is_empty());
}

#[test]
fn several_choices_match_the_last_part_and_skip_the_named() {
    let spec = tags();
    assert_eq!(matching_choices(&spec, "Red;"), vec![1, 2]);
    assert_eq!(matching_choices(&spec, "red; b"), vec![2]);
    assert_eq!(matching_choices(&spec, "Red;Green;r"), Vec::<u32>::new(), "both are named");
    assert_eq!(with_choice(&spec, "Red;bl", 2), "Red;Blue");
    assert_eq!(with_choice(&spec, "Red; ", 1), "Red;Green");
    assert_eq!(with_choice(&spec, "", 0), "Red");
    assert_eq!(with_choice(&spec, ";;gr", 1), "Green", "empty parts are dropped");
    assert_eq!(with_choice(&spec, "Red", 9), "Red", "an unknown choice changes nothing");
    assert_eq!(with_choice(&status(), "re", 1), "Reopened");
}

#[test]
fn dates_step_by_days_and_months() {
    let spec = ColumnSpec::new("due", "Due", ColumnType::Date);
    let today = day(2026, 12, 8);
    assert_eq!(step_date(&spec, "", 0, 0, today).as_deref(), Some("2026-12-08"));
    assert_eq!(step_date(&spec, "nonsense", 1, 0, today).as_deref(), Some("2026-12-09"));
    assert_eq!(step_date(&spec, "2026-12-31", 1, 0, today).as_deref(), Some("2027-01-01"));
    assert_eq!(step_date(&spec, "2026-01-31", 0, 1, today).as_deref(), Some("2026-02-28"));
    assert_eq!(step_date(&spec, "2024-03-31", 0, -1, today).as_deref(), Some("2024-02-29"));
    assert_eq!(step_date(&spec, "2026-01-15", 0, -13, today).as_deref(), Some("2024-12-15"));
    assert_eq!(step_date(&spec, "9999-12-31", 1, 0, today), None, "past the calendar's end");
    assert_eq!(step_date(&spec, "9999-12-15", 0, 1, today), None);
    let text = ColumnSpec::new("t", "T", ColumnType::Text);
    assert_eq!(step_date(&text, "", 1, 0, today), None, "only dates step");
    assert_eq!(add_months(day(2026, 8, 31), 1), Some(day(2026, 9, 30)));
    assert_eq!(add_months(day(2026, 8, 31), 6), Some(day(2027, 2, 28)));
}

#[test]
fn date_times_keep_their_time_of_day() {
    let spec = ColumnSpec::new("at", "At", ColumnType::DateTime);
    let today = day(2026, 12, 8);
    assert_eq!(
        step_date(&spec, "2026-12-08T14:30:00Z", 1, 0, today).as_deref(),
        Some("2026-12-09T14:30:00Z")
    );
    assert_eq!(step_date(&spec, "", 0, 0, today).as_deref(), Some("2026-12-08T00:00:00Z"));
    assert_eq!(edited_day(&spec, "2026-12-08T23:59"), Some(today));
    assert_eq!(
        with_day(&spec, "1999-01-01T08:15:00.5Z", today).as_deref(),
        Some("2026-12-08T08:15:00.500000Z")
    );
}

#[test]
fn a_month_is_six_weeks_from_the_week_start() {
    // December 2026 begins on a Tuesday.
    let first = day(2026, 12, 1);
    assert_eq!(weekday(first), 1);
    assert_eq!(weekday(0), 3, "1970-01-01 was a Thursday");
    assert_eq!(weekday(-1), 2);
    let month = MonthGrid::of(day(2026, 12, 8), 0);
    assert_eq!((month.year, month.month), (2026, 12));
    assert_eq!(month.first, day(2026, 11, 30), "a Monday start shows the 30th first");
    assert_eq!(month.day(0, 1), first);
    assert_eq!(month.day(5, 6), day(2027, 1, 10));
    assert_eq!(month.day(99, 99), month.day(5, 6), "a cell past the grid is its last");
    assert!(month.holds(first) && !month.holds(month.first));
    assert_eq!(month.title(), "December 2026");
    let sunday = MonthGrid::of(first, 6);
    assert_eq!(sunday.first, day(2026, 11, 29));
    assert_eq!(MonthGrid::weekdays(6)[0], "Su");
    assert_eq!(MonthGrid::weekdays(0)[6], "Su");
    // A month that starts on the week's first day shows no day before.
    let june = MonthGrid::of(day(2026, 6, 20), 0);
    assert_eq!(june.first, day(2026, 6, 1));
}

#[test]
fn a_month_at_the_ends_of_the_day_count_does_not_overflow() {
    for today in [i32::MIN, i32::MIN + 1, -1, 0, i32::MAX - 1, i32::MAX] {
        for start in 0..8 {
            let month = MonthGrid::of(today, start);
            assert!((1..=12).contains(&month.month));
            let mut last = month.day(0, 0);
            for week in 0..MonthGrid::WEEKS {
                for place in 0..7 {
                    let day = month.day(week, place);
                    assert!(day >= last, "cells never go back");
                    last = day;
                    let _ = month.holds(day);
                }
            }
            assert!(!month.title().is_empty());
        }
    }
    let month = MonthGrid::of(i32::MAX, 0);
    assert_eq!(month.day(5, 6), i32::MAX, "the last cells stop at the range's end");
    assert_eq!(MonthGrid::of(i32::MIN, 3).first, i32::MIN);
}
