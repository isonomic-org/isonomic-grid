// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Date-times in the view's zone in a grid: shown, typed and copied
//! there, and shown again when the zone changes.

use grid_core::{ColumnSpec, ColumnType, FilterContext, Table, Value};
use grid_gpui::GridState;
use ui::{AppContext as _, TestAppContext};

#[test]
fn moments_show_and_are_typed_in_the_view_zone() {
    let mut table = Table::new(vec![
        ColumnSpec::new("at", "At", ColumnType::DateTime),
        ColumnSpec::new("day", "Day", ColumnType::Date),
    ]);
    // 2026-03-01T23:30:00Z.
    let late = 1_772_407_800_000_000;
    table.push(&[Value::DateTime(late), Value::Null]).unwrap();
    let mut cx = TestAppContext::single();
    let state = cx.new(|cx| GridState::new(table, cx));
    state.update(&mut cx, |state, cx| {
        assert_eq!(state.cell_text(0, 0), "2026-03-01T23:30:00Z");
        assert!(state.is_numeric(0) && state.is_numeric(1));
        let context = FilterContext { today: 20_513, utc_offset_minutes: 60, week_start: 0 };
        state.set_filter_context(context, cx);
        assert_eq!(state.time_zone_minutes(), 60);
        assert_eq!(state.cell_text(0, 0), "2026-03-02T00:30:00+01:00");
        assert_eq!(state.plain_text(0, 0), "2026-03-02T00:30:00+01:00");
        // Typed without an offset, a time is the view's local time.
        state.set_cell_text(0, 0, "2026-03-02 01:30", cx).unwrap();
        assert_eq!(state.table().get(0, 0), Value::DateTime(late + 3_600_000_000));
        state.set_cell_text(0, 1, "2024-02-29", cx).unwrap();
        assert_eq!(state.table().get(0, 1), Value::Date(19_782));
        assert!(state.set_cell_text(0, 1, "2023-02-29", cx).is_err());
    });
}

#[test]
fn a_registered_type_over_moments_writes_its_own_text() {
    use grid_formats::{TypeEntry, TypeRegistry};
    let spec = ColumnSpec::new("at", "At", ColumnType::DateTime).type_name("stamp");
    let mut table = Table::new(vec![spec]);
    table.push(&[Value::DateTime(1_772_407_800_000_000)]).unwrap();
    let mut types = TypeRegistry::new();
    let stamp = TypeEntry::new("stamp", ColumnType::DateTime).display(|_, _| "stamp".into());
    types.register(stamp).unwrap();
    let mut cx = TestAppContext::single();
    let state = cx.new(|cx| GridState::new(table, cx));
    state.update(&mut cx, |state, cx| {
        state.set_types(types, cx);
        let context = FilterContext { today: 20_513, utc_offset_minutes: 60, week_start: 0 };
        state.set_filter_context(context, cx);
        assert_eq!(state.cell_text(0, 0), "stamp");
        // Its plain text is the type's too, in UTC.
        assert_eq!(state.plain_text(0, 0), "2026-03-01T23:30:00Z");
    });
}
