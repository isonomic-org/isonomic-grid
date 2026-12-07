// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Column filters: the conditions each type offers and the rows each
//! one keeps.

use grid_core::*;
use grid_query::matching;

/// Monday 2024-03-04, counted in days since 1970-01-01.
const MONDAY: i32 = 19_786;

fn context(today: i32) -> FilterContext {
    FilterContext { today, utc_offset_minutes: 0, week_start: 0 }
}

fn table() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
        ColumnSpec::new("x", "X", ColumnType::Float),
        ColumnSpec::new("day", "Day", ColumnType::Date),
        ColumnSpec::new("at", "At", ColumnType::DateTime),
        ColumnSpec::new("kind", "Kind", ColumnType::Choice).choices(&["a", "b"]),
    ]);
    let hour = 3_600_000_000i64;
    let rows: [[Value; 6]; 5] = [
        [
            Value::text("Élan"),
            Value::Int(1),
            Value::Float(0.5),
            Value::Date(MONDAY),
            Value::DateTime(i64::from(MONDAY) * 24 * hour + hour),
            Value::Choice(0),
        ],
        [
            Value::text(""),
            Value::Int(5),
            Value::Float(f64::NAN),
            Value::Date(MONDAY - 1),
            Value::DateTime(i64::from(MONDAY) * 24 * hour - hour),
            Value::Choice(1),
        ],
        [Value::Null, Value::Null, Value::Null, Value::Null, Value::Null, Value::Null],
        [
            Value::text("elan vital"),
            Value::Int(10),
            Value::Float(10.0),
            Value::Date(MONDAY + 6),
            Value::DateTime(i64::from(MONDAY + 7) * 24 * hour),
            Value::Choice(0),
        ],
        [
            Value::text("other"),
            Value::Int(-3),
            Value::Float(-1.0),
            Value::Date(MONDAY - 10),
            Value::DateTime(0),
            Value::Choice(1),
        ],
    ];
    for row in rows {
        table.push(&row).unwrap();
    }
    table
}

fn rows_with(
    table: &Table,
    column: &str,
    condition: Condition,
    context: FilterContext,
) -> Vec<u32> {
    let spec = &table.specs()[table.column_index(&ColumnId::new(column)).unwrap()];
    let filter = ColumnFilter::new(column, condition).to_filter(spec, &context).unwrap();
    matching(table, &filter).unwrap().ones()
}

fn rows(table: &Table, column: &str, condition: Condition) -> Vec<u32> {
    rows_with(table, column, condition, context(MONDAY))
}

#[test]
fn text_conditions() {
    let t = table();
    assert_eq!(rows(&t, "name", Condition::Contains("ELAN".into())), [0, 3]);
    assert_eq!(rows(&t, "name", Condition::NotContains("elan".into())), [1, 2, 4], "keeps empty");
    assert_eq!(rows(&t, "name", Condition::StartsWith("elan v".into())), [3]);
    assert_eq!(rows(&t, "name", Condition::Equals(Value::text("other"))), [4]);
    assert_eq!(rows(&t, "name", Condition::NotEquals(Value::text("other"))), [0, 1, 2, 3]);
    assert_eq!(rows(&t, "name", Condition::IsEmpty), [1, 2], "null and the empty string");
    assert_eq!(rows(&t, "name", Condition::IsNotEmpty), [0, 3, 4]);
    let set = Condition::InSet(vec![Value::text("other"), Value::Null]);
    assert_eq!(rows(&t, "name", set), [1, 2, 4], "a null in the set picks the empty cells");
}

#[test]
fn number_conditions() {
    let t = table();
    assert_eq!(rows(&t, "n", Condition::Between(Value::Int(1), Value::Int(5))), [0, 1]);
    assert_eq!(rows(&t, "n", Condition::Between(Value::Int(5), Value::Int(1))), Vec::<u32>::new());
    assert_eq!(rows(&t, "n", Condition::Less(Value::Int(1))), [4]);
    assert_eq!(rows(&t, "n", Condition::AtMost(Value::Int(1))), [0, 4]);
    assert_eq!(rows(&t, "n", Condition::Greater(Value::Int(5))), [3]);
    assert_eq!(rows(&t, "n", Condition::AtLeast(Value::Int(5))), [1, 3]);
    assert_eq!(rows(&t, "n", Condition::NotEquals(Value::Int(5))), [0, 2, 3, 4]);
    assert_eq!(rows(&t, "n", Condition::InSet(vec![Value::Int(10), Value::Int(-3)])), [3, 4]);
    assert_eq!(rows(&t, "n", Condition::IsEmpty), [2]);
    // A float column takes integer operands, and its set can pick
    // not-a-number.
    assert_eq!(rows(&t, "x", Condition::Greater(Value::Int(0))), [0, 1, 3]);
    assert_eq!(rows(&t, "x", Condition::InSet(vec![Value::Float(f64::NAN)])), [1]);
}

#[test]
fn choice_conditions() {
    let t = table();
    assert_eq!(rows(&t, "kind", Condition::Equals(Value::Choice(1))), [1, 4]);
    assert_eq!(rows(&t, "kind", Condition::NotEquals(Value::Choice(1))), [0, 2, 3]);
    assert_eq!(rows(&t, "kind", Condition::InSet(vec![Value::Choice(0), Value::Null])), [0, 2, 3]);
}

#[test]
fn relative_dates_on_a_date_column() {
    let t = table();
    let within = |preset| rows(&t, "day", Condition::Within(preset));
    assert_eq!(within(DatePreset::Today), [0]);
    assert_eq!(within(DatePreset::Yesterday), [1]);
    assert_eq!(within(DatePreset::ThisWeek), [0, 3], "Monday to Sunday");
    assert_eq!(within(DatePreset::LastWeek), [1]);
    assert_eq!(within(DatePreset::LastDays(2)), [0, 1]);
    assert_eq!(within(DatePreset::LastDays(0)), Vec::<u32>::new());
    assert_eq!(within(DatePreset::NextDays(7)), [0, 3]);
    assert_eq!(within(DatePreset::ThisMonth), [0, 1, 3], "March 2024");
    assert_eq!(within(DatePreset::LastMonth), [4], "February 2024");
    assert_eq!(within(DatePreset::ThisYear), [0, 1, 3, 4]);
    // A week that starts on Sunday puts the Sunday before into this week.
    let sunday_weeks = FilterContext { week_start: 6, ..context(MONDAY) };
    let this_week = rows_with(&t, "day", Condition::Within(DatePreset::ThisWeek), sunday_weeks);
    assert_eq!(this_week, [0, 1]);
}

#[test]
fn spans_cross_months_and_years() {
    let on = |today| FilterContext { today, utc_offset_minutes: 0, week_start: 0 };
    // 2024-01-15 is day 19_737; December 2023 starts on day 19_692.
    assert_eq!(span(DatePreset::LastMonth, &on(19_737)), (19_692, 19_723));
    assert_eq!(span(DatePreset::LastYear, &on(19_737)), (19_358, 19_723));
    assert_eq!(
        span(DatePreset::NextMonth, &on(19_737)),
        (19_754, 19_783),
        "February of a leap year"
    );
    // Before 1970 and at the ends of the range: no panic, a valid span.
    assert_eq!(span(DatePreset::ThisYear, &on(-1)), (-365, 0), "1969");
    for today in [i32::MIN, i32::MAX] {
        for preset in [DatePreset::ThisWeek, DatePreset::NextYear, DatePreset::LastDays(u16::MAX)] {
            let (start, end) = span(preset, &on(today));
            assert!(start <= end, "{preset:?} at {today}");
        }
    }
}

#[test]
fn relative_dates_on_a_date_time_column_use_the_view_zone() {
    let t = table();
    let today = Condition::Within(DatePreset::Today);
    assert_eq!(rows(&t, "at", today.clone()), [0], "in UTC, one in the morning only");
    // Two hours east of UTC, 23:00 the evening before is already today.
    let east = FilterContext { utc_offset_minutes: 120, ..context(MONDAY) };
    assert_eq!(rows_with(&t, "at", today.clone(), east), [0, 1]);
    let west = FilterContext { utc_offset_minutes: -120, ..context(MONDAY) };
    assert_eq!(rows_with(&t, "at", today, west), Vec::<u32>::new());
}

#[test]
fn refused_conditions() {
    let t = table();
    let spec = |name: &str| t.specs()[t.column_index(&ColumnId::new(name)).unwrap()].clone();
    let try_on = |name: &str, condition| {
        ColumnFilter::new(name, condition).to_filter(&spec(name), &context(MONDAY))
    };
    assert!(matches!(
        try_on("n", Condition::Contains("1".into())),
        Err(SourceError::Unsupported(_))
    ));
    assert!(matches!(try_on("name", Condition::Within(DatePreset::Today)), Err(_)));
    assert!(matches!(
        try_on("n", Condition::Equals(Value::text("1"))),
        Err(SourceError::WrongType(_))
    ));
    assert!(matches!(try_on("n", Condition::Equals(Value::Null)), Err(SourceError::WrongType(_))));
    assert!(matches!(
        ColumnFilter::new("n", Condition::IsEmpty).to_filter(&spec("x"), &context(MONDAY)),
        Err(SourceError::UnknownColumn)
    ));
}

#[test]
fn every_type_offers_its_conditions_and_empty_tests() {
    use ColumnType::*;
    for ty in [
        Bool, Int, Float, Decimal, Text, Date, DateTime, Duration, Choice, Choices, Ref, Json,
        Bytes, Custom,
    ] {
        let offered = conditions_for(ty);
        assert!(offered.contains(&ConditionKind::IsEmpty), "{ty:?}");
        let spec = ColumnSpec::new("c", "C", ty);
        for kind in offered {
            if *kind == ConditionKind::IsEmpty || *kind == ConditionKind::IsNotEmpty {
                let condition = if *kind == ConditionKind::IsEmpty {
                    Condition::IsEmpty
                } else {
                    Condition::IsNotEmpty
                };
                let filter = ColumnFilter::new("c", condition).to_filter(&spec, &context(0));
                assert!(filter.is_ok(), "{ty:?} {kind:?}");
            }
        }
    }
    assert!(conditions_for(Text).contains(&ConditionKind::Contains));
    assert!(!conditions_for(Int).contains(&ConditionKind::Contains));
    assert!(conditions_for(Date).contains(&ConditionKind::Within));
}

#[test]
fn a_column_filter_reads_back_from_json() {
    let filter = ColumnFilter::new("day", Condition::Within(DatePreset::LastDays(30)));
    let text = serde_json::to_string(&filter).unwrap();
    assert_eq!(serde_json::from_str::<ColumnFilter>(&text).unwrap(), filter);
}

#[test]
fn a_filter_without_one_column() {
    let id = |name: &str| ColumnId::new(name);
    let on = |name: &str| Filter::IsNull { column: id(name) };
    let both = Filter::All(vec![on("a"), on("b"), Filter::Not(Box::new(on("a")))]);
    assert_eq!(both.without(&id("a")), Some(Filter::All(vec![on("b")])));
    assert_eq!(on("a").without(&id("a")), None);
    assert_eq!(on("b").without(&id("a")), Some(on("b")));
    let mixed = Filter::Any(vec![on("a"), on("b")]);
    assert_eq!(mixed.without(&id("a")), Some(mixed.clone()), "a part mixing columns stays");
}
