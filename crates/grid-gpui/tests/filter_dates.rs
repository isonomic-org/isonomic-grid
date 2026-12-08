// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Relative-date conditions on the grid's state: refused until the
//! host says what day it is, and measured again when it changes.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{open_table, text};
use grid_core::{
    ColumnFilter, ColumnId, ColumnSpec, ColumnType, Compare, Condition, DatePreset, Filter,
    FilterContext, FilterTree, Table, Value, ViewQuery,
};
use grid_gpui::{GridEvent, GridState, GridView};
use ui::{Entity, TestAppContext, VisualTestContext};

/// 2024-10-04, a Friday.
const FRIDAY: i32 = 20_000;

/// One row a day from eight days before `FRIDAY` to ten after.
fn days() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("day", "Day", ColumnType::Date),
    ]);
    for day in FRIDAY - 8..=FRIDAY + 10 {
        table.push(&[Value::text(&format!("d{day}")), Value::Date(day)]).unwrap();
    }
    table
}

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    view.update(cx, |view, cx| view.state().update(cx, f))
}

/// The first and last day shown, and how many rows.
fn shown(view: &Entity<GridView>, cx: &mut VisualTestContext) -> (String, String, usize) {
    let rows = with(view, cx, |state, _| state.row_count());
    (text(view, cx, 0, 0), text(view, cx, rows.saturating_sub(1), 0), rows)
}

fn on(today: i32, week_start: u8) -> FilterContext {
    FilterContext { today, utc_offset_minutes: 0, week_start }
}

#[ui::test]
fn relative_dates_wait_for_the_day_and_follow_it(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, days());
    let events = Rc::new(RefCell::new(Vec::new()));
    let seen = events.clone();
    let state = view.read_with(cx, |view, _| view.state().clone());
    cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &GridEvent, _| seen.borrow_mut().push(event.clone()))
            .detach()
    });
    let day = ColumnId::new("day");
    let this_week = Condition::Within(DatePreset::ThisWeek);

    // Before the host sets the day, a relative date is refused.
    assert_eq!(with(&view, cx, |state, _| state.filter_context()), None);
    let set =
        with(&view, cx, |state, cx| state.set_column_filter(&day, Some(this_week.clone()), cx));
    assert!(!set);
    assert!(events.borrow().iter().any(|e| matches!(e, GridEvent::Refused(_))));
    assert_eq!(with(&view, cx, |state, _| state.column_filter(&day).cloned()), None);
    assert_eq!(shown(&view, cx).2, 19);
    // A fixed date needs no day.
    let fixed = Condition::AtLeast(Value::Date(FRIDAY + 9));
    assert!(with(&view, cx, |state, cx| state.set_column_filter(&day, Some(fixed), cx)));
    assert_eq!(shown(&view, cx).2, 2);

    // Weeks from Monday: Monday 30 September to Sunday 6 October.
    assert!(with(&view, cx, |state, cx| state.set_filter_context(on(FRIDAY, 0), cx)));
    assert!(with(&view, cx, |state, cx| state.set_column_filter(
        &day,
        Some(this_week.clone()),
        cx
    )));
    assert_eq!(shown(&view, cx), ("d19996".into(), "d20002".into(), 7));
    // Weeks from Sunday: the same condition is measured again.
    assert!(with(&view, cx, |state, cx| state.set_filter_context(on(FRIDAY, 6), cx)));
    assert_eq!(shown(&view, cx), ("d19995".into(), "d20001".into(), 7));
    // A week later.
    assert!(with(&view, cx, |state, cx| state.set_filter_context(on(FRIDAY + 7, 6), cx)));
    assert_eq!(shown(&view, cx), ("d20002".into(), "d20008".into(), 7));
    assert_eq!(with(&view, cx, |state, _| state.column_filter(&day).cloned()), Some(this_week));
    assert_eq!(with(&view, cx, |state, _| state.filter_context()), Some(on(FRIDAY + 7, 6)));
}

#[ui::test]
fn a_query_the_data_cannot_answer_leaves_the_day_and_the_query(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, days());
    assert!(with(&view, cx, |state, cx| state.set_filter_context(on(FRIDAY, 0), cx)));
    let before = with(&view, cx, |state, _| state.query().clone());
    // A filter on a column the table lacks: the query is refused
    // whole, so the view keeps its query and can still move its day.
    let missing =
        Filter::Is { column: ColumnId::new("missing"), compare: Compare::Eq, value: Value::Int(1) };
    let query = ViewQuery { filter: Some(missing), ..ViewQuery::default() };
    with(&view, cx, |state, cx| state.set_query(query, cx));
    assert_eq!(with(&view, cx, |state, _| state.query().clone()), before);
    assert!(with(&view, cx, |state, cx| state.set_filter_context(on(FRIDAY + 1, 0), cx)));
    assert_eq!(with(&view, cx, |state, _| state.filter_context()), Some(on(FRIDAY + 1, 0)));
}

#[ui::test]
fn a_built_tree_measures_its_relative_dates_again(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, days());
    let tree = FilterTree::Group {
        any: true,
        parts: vec![
            FilterTree::Rule(ColumnFilter::new("day", Condition::Within(DatePreset::Today))),
            FilterTree::Rule(ColumnFilter::new("day", Condition::Within(DatePreset::Tomorrow))),
        ],
    };
    // Before the day is known the tree is refused and nothing changes.
    assert!(!with(&view, cx, |state, cx| state.set_filter_tree(Some(tree.clone()), cx)));
    assert_eq!(with(&view, cx, |state, _| state.filter_tree().cloned()), None);

    assert!(with(&view, cx, |state, cx| state.set_filter_context(on(FRIDAY, 0), cx)));
    assert!(with(&view, cx, |state, cx| state.set_filter_tree(Some(tree.clone()), cx)));
    let today = |day: i32| (format!("d{day}"), format!("d{}", day + 1), 2);
    assert_eq!(shown(&view, cx), today(FRIDAY));
    // A new day moves the tree's spans with it; the tree is kept.
    assert!(with(&view, cx, |state, cx| state.set_filter_context(on(FRIDAY + 3, 0), cx)));
    assert_eq!(shown(&view, cx), today(FRIDAY + 3));
    assert_eq!(with(&view, cx, |state, _| state.filter_tree().cloned()), Some(tree));
    assert!(matches!(with(&view, cx, |state, _| state.built_filter()), Ok(Some(_))));
}
