// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Assistive technology hears a date-time with its month named, in
//! the view's zone, with the zone said; a change of zone is heard at
//! once.

extern crate ui as gpui;

mod common;

use common::{open_table, settle};
use grid_core::{ColumnSpec, ColumnType, FilterContext, Table, Value};
use grid_gpui::AccessibleRole;
use ui::TestAppContext;

#[ui::test]
fn a_date_time_is_heard_in_the_views_zone(cx: &mut TestAppContext) {
    let mut table = Table::new(vec![ColumnSpec::new("at", "At", ColumnType::DateTime)]);
    // 2024-02-29T23:30:00Z.
    table.push(&[Value::DateTime(1_709_249_400_000_000)]).unwrap();
    let (view, cx) = open_table(cx, table);
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    settle(cx);
    let heard = |view: &ui::Entity<grid_gpui::GridView>, cx: &mut ui::VisualTestContext| {
        let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
        let cell = nodes.iter().find(|n| n.role == AccessibleRole::Cell && n.row == Some(0));
        cell.map(|node| node.value.clone()).unwrap_or_default()
    };
    assert_eq!(heard(&view, cx), "29 February 2024, 23:30 UTC");
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let east = FilterContext { today: 0, utc_offset_minutes: 90, week_start: 0 };
            assert!(state.set_filter_context(east, cx));
        })
    });
    settle(cx);
    // East of UTC, 23:30 is the next day.
    assert_eq!(heard(&view, cx), "1 March 2024, 01:00 UTC+01:30");
    let drawn = view.update(cx, |view, cx| view.drawn_text(0, 0, cx));
    assert_eq!(drawn.as_deref(), Some("2024-03-01T01:00:00+01:30"), "and drawn anew");
}
