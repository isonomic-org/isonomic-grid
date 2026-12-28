// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Dates and date-times converted to and from each other and text, as
//! a retype does.

use grid_core::{ColumnSpec, ColumnType, Table, Value, convert_value, retyped_spec};

fn spec(ty: ColumnType) -> ColumnSpec {
    ColumnSpec::new("d", "D", ty)
}

fn convert(value: Value, from: ColumnType, to: ColumnType) -> Option<Value> {
    convert_value(&value, &spec(from), &spec(to))
}

const DAY: i64 = 86_400_000_000;

#[test]
fn a_date_becomes_midnight_and_a_date_time_its_day() {
    use ColumnType::{Date, DateTime};
    assert_eq!(convert(Value::Date(20_000), Date, DateTime), Some(Value::DateTime(20_000 * DAY)));
    let late = 20_000 * DAY + DAY - 1;
    assert_eq!(convert(Value::DateTime(late), DateTime, Date), Some(Value::Date(20_000)));
    // Before 1970 the day is still the one it falls on.
    assert_eq!(convert(Value::DateTime(-1), DateTime, Date), Some(Value::Date(-1)));
}

#[test]
fn dates_and_date_times_write_iso_text_and_read_it_back() {
    use ColumnType::{Date, DateTime, Text};
    let cases = [
        (Value::Date(0), "1970-01-01"),
        (Value::Date(-1), "1969-12-31"),
        (Value::Date(11_016), "2000-02-29"),
        (Value::Date(20_513), "2026-03-01"),
    ];
    for (value, text) in cases {
        assert_eq!(convert(value.clone(), Date, Text), Some(Value::text(text)));
        assert_eq!(convert(Value::text(text), Text, Date), Some(value));
    }
    let at = 20_513 * DAY + (9 * 3600 + 30 * 60) * 1_000_000;
    assert_eq!(
        convert(Value::DateTime(at), DateTime, Text),
        Some(Value::text("2026-03-01T09:30:00Z"))
    );
    for text in ["2026-03-01T09:30:00Z", "2026-03-01 09:30", "2026-03-01T11:30:00+02:00"] {
        assert_eq!(convert(Value::text(text), Text, DateTime), Some(Value::DateTime(at)), "{text}");
    }
    let fine = at + 250_000;
    let written = convert(Value::DateTime(fine), DateTime, Text).unwrap();
    assert_eq!(written, Value::text("2026-03-01T09:30:00.25Z"));
    assert_eq!(convert(written, Text, DateTime), Some(Value::DateTime(fine)));
    // A date alone reads as midnight; a date-time as a date, its day.
    assert_eq!(
        convert(Value::text("2026-03-01"), Text, DateTime),
        Some(Value::DateTime(20_513 * DAY))
    );
    assert_eq!(
        convert(Value::text("2026-03-01T23:00:00-02:00"), Text, Date),
        Some(Value::Date(20_514))
    );
}

#[test]
fn text_that_is_not_a_date_is_lost() {
    use ColumnType::{Date, DateTime, Text};
    for text in ["2026-02-30", "2026-13-01", "26-03-01", "March 1", "2026-03-01T25:00", "x"] {
        assert_eq!(convert(Value::text(text), Text, Date), None, "{text}");
        assert_eq!(convert(Value::text(text), Text, DateTime), None, "{text}");
    }
}

#[test]
fn a_retype_preview_counts_dates_read_from_text() {
    let mut table = Table::new(vec![spec(ColumnType::Text)]);
    for text in ["2026-03-01", "soon", "1999-12-31", ""] {
        let value = if text.is_empty() { Value::Null } else { Value::text(text) };
        table.push(&[value]).unwrap();
    }
    let to = retyped_spec(&spec(ColumnType::Text), ColumnType::Date);
    let preview = table.retype_preview(&grid_core::ColumnId::new("d"), &to).unwrap();
    assert_eq!((preview.converted, preview.lost, preview.empty), (2, 1, 1));
}
