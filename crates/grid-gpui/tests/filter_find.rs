// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Column filters, facets, find and the status line on a grid in a
//! headless window.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{open, text};
use grid_core::{ColumnId, Compare, Condition, Direction, Filter, Value, ViewQuery};
use grid_gpui::{GridEvent, GridState, GridView};
use grid_interact::Cell;
use ui::{Entity, TestAppContext, VisualTestContext};

fn col(name: &str) -> ColumnId {
    ColumnId::new(name)
}

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    view.update(cx, |view, cx| view.state().update(cx, f))
}

fn shown(view: &Entity<GridView>, cx: &mut VisualTestContext, column: usize) -> Vec<String> {
    let rows = with(view, cx, |state, _| state.row_count());
    (0..rows).map(|row| text(view, cx, row, column)).collect()
}

#[ui::test]
fn column_conditions_combine_and_clear(cx: &mut TestAppContext) {
    // Twelve rows: teams core, apps, infra in turn; n from 12 down to 1.
    let (view, cx) = open(cx, 12);
    let set = with(&view, cx, |state, cx| {
        state.set_column_filter(&col("team"), Some(Condition::Equals(Value::text("core"))), cx)
    });
    assert!(set);
    assert_eq!(shown(&view, cx, 0), ["row 000000", "row 000003", "row 000006", "row 000009"]);
    with(&view, cx, |state, cx| {
        state.set_column_filter(&col("n"), Some(Condition::AtMost(Value::Int(9))), cx)
    });
    assert_eq!(shown(&view, cx, 0), ["row 000003", "row 000006", "row 000009"]);
    // Replacing a column's condition keeps the other.
    with(&view, cx, |state, cx| {
        state.set_column_filter(&col("team"), Some(Condition::Equals(Value::text("apps"))), cx)
    });
    assert_eq!(shown(&view, cx, 0), ["row 000004", "row 000007", "row 000010"]);
    assert_eq!(
        with(&view, cx, |state, _| state.column_filter(&col("team")).cloned()),
        Some(Condition::Equals(Value::text("apps")))
    );
    // The search goes on top and leaves the conditions in place.
    with(&view, cx, |state, cx| state.set_search("0007", cx));
    assert_eq!(shown(&view, cx, 0), ["row 000007"]);
    assert_eq!(with(&view, cx, |state, _| state.column_filters().len()), 2);
    with(&view, cx, |state, cx| state.set_search("", cx));
    with(&view, cx, |state, cx| state.set_column_filter(&col("team"), None, cx));
    assert_eq!(shown(&view, cx, 0).len(), 9, "n at most 9");
    with(&view, cx, |state, cx| state.clear_filters(cx));
    assert_eq!(shown(&view, cx, 0).len(), 12);
    assert_eq!(with(&view, cx, |state, _| state.query().filter.clone()), None);
}

#[ui::test]
fn a_refused_condition_changes_nothing_and_says_why(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    let events = Rc::new(RefCell::new(Vec::new()));
    let seen = events.clone();
    let state = view.read_with(cx, |view, _| view.state().clone());
    cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &GridEvent, _| seen.borrow_mut().push(event.clone()))
            .detach()
    });
    with(&view, cx, |state, cx| {
        state.set_column_filter(&col("n"), Some(Condition::Greater(Value::Int(3))), cx)
    });
    let before = shown(&view, cx, 0);
    let refused = with(&view, cx, |state, cx| {
        state.set_column_filter(&col("n"), Some(Condition::Contains("1".into())), cx)
    });
    assert!(!refused);
    let wrong = with(&view, cx, |state, cx| {
        state.set_column_filter(&col("n"), Some(Condition::Equals(Value::text("x"))), cx)
    });
    assert!(!wrong);
    assert_eq!(shown(&view, cx, 0), before);
    assert_eq!(
        with(&view, cx, |state, _| state.column_filter(&col("n")).cloned()),
        Some(Condition::Greater(Value::Int(3)))
    );
    let refusals = events.borrow().iter().filter(|e| matches!(e, GridEvent::Refused(_))).count();
    assert_eq!(refusals, 2);
}

#[ui::test]
fn a_built_filter_sits_beside_the_column_conditions(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    let built = Filter::Any(vec![
        Filter::Is { column: col("n"), compare: Compare::Le, value: Value::Int(2) },
        Filter::Is { column: col("n"), compare: Compare::Ge, value: Value::Int(11) },
    ]);
    with(&view, cx, |state, cx| state.set_built_filter(Some(built.clone()), cx));
    assert_eq!(shown(&view, cx, 2), ["12", "11", "2", "1"]);
    assert_eq!(with(&view, cx, |state, _| state.query().filter.clone()), Some(built.clone()));
    with(&view, cx, |state, cx| {
        state.set_column_filter(&col("team"), Some(Condition::Equals(Value::text("core"))), cx)
    });
    assert_eq!(shown(&view, cx, 2), ["12"]);
    // A query set as a whole takes over its filter as the built one,
    // and the column conditions go.
    let other = Filter::Is { column: col("n"), compare: Compare::Le, value: Value::Int(3) };
    let query = ViewQuery { filter: Some(other.clone()), ..ViewQuery::default() };
    with(&view, cx, |state, cx| state.set_query(query, cx));
    assert_eq!(with(&view, cx, |state, _| state.column_filters().len()), 0);
    assert_eq!(with(&view, cx, |state, _| state.column_filter(&col("team")).cloned()), None);
    assert_eq!(with(&view, cx, |state, _| state.built_filter().cloned()), Some(other.clone()));
    assert_eq!(with(&view, cx, |state, _| state.query().filter.clone()), Some(other));
    assert_eq!(shown(&view, cx, 2), ["3", "2", "1"]);
    // A column condition set after that goes beside it.
    with(&view, cx, |state, cx| {
        state.set_column_filter(&col("team"), Some(Condition::Equals(Value::text("infra"))), cx)
    });
    assert_eq!(shown(&view, cx, 2), ["1"]);
    // A query without a filter clears both.
    with(&view, cx, |state, cx| state.set_query(ViewQuery::default(), cx));
    assert_eq!(with(&view, cx, |state, _| state.built_filter().cloned()), None);
    assert_eq!(with(&view, cx, |state, _| state.column_filters().len()), 0);
    assert_eq!(shown(&view, cx, 2).len(), 12);
}

#[ui::test]
fn a_sort_keeps_the_column_conditions(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    with(&view, cx, |state, cx| {
        state.set_column_filter(&col("team"), Some(Condition::Equals(Value::text("core"))), cx)
    });
    let conditions = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        with(view, cx, |state, _| state.column_filters().to_vec())
    };
    let before = conditions(&view, cx);
    // From the column menu.
    with(&view, cx, |state, cx| state.sort(2, Some(Direction::Ascending), cx));
    assert_eq!(shown(&view, cx, 2), ["3", "6", "9", "12"]);
    assert_eq!(conditions(&view, cx), before);
    with(&view, cx, |state, cx| state.sort(2, None, cx));
    assert_eq!(shown(&view, cx, 2), ["12", "9", "6", "3"]);
    // From a header click, ascending then descending.
    with(&view, cx, |state, cx| state.sort_by(0, cx));
    with(&view, cx, |state, cx| state.sort_by(0, cx));
    assert_eq!(shown(&view, cx, 0), ["row 000009", "row 000006", "row 000003", "row 000000"]);
    assert_eq!(conditions(&view, cx), before);
    let filter = with(&view, cx, |state, _| state.query().filter.clone());
    assert_eq!(
        filter,
        Some(Filter::All(vec![Filter::Is {
            column: col("team"),
            compare: Compare::Eq,
            value: Value::text("core")
        }]))
    );
}

#[ui::test]
fn a_menu_facet_keeps_the_built_filter_whole(cx: &mut TestAppContext) {
    // Twelve rows: teams core, apps, infra in turn; n from 12 down to 1.
    let (view, cx) = open(cx, 12);
    // Core rows, or n of 11 or more (the first core and apps rows).
    let built = Filter::Any(vec![
        Filter::Is { column: col("team"), compare: Compare::Eq, value: Value::text("core") },
        Filter::Is { column: col("n"), compare: Compare::Ge, value: Value::Int(11) },
    ]);
    with(&view, cx, |state, cx| {
        state.set_built_filter(Some(built), cx);
        state.set_column_filter(&col("team"), Some(Condition::Equals(Value::text("apps"))), cx)
    });
    assert_eq!(shown(&view, cx, 0), ["row 000001"]);
    // The team menu leaves out its own condition, not the built
    // filter that also tests the team.
    let teams = with(&view, cx, |state, _| state.facet(1, "")).unwrap();
    assert_eq!(teams.values, [(Value::text("apps"), 1), (Value::text("core"), 4)]);
    assert_eq!(teams.rows, 5);
    // The n menu counts under both.
    let n = with(&view, cx, |state, _| state.facet(2, "")).unwrap();
    assert_eq!(n.values, [(Value::Int(11), 1)]);
}

#[ui::test]
fn a_menu_facet_counts_against_the_other_conditions(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    with(&view, cx, |state, cx| {
        state.set_column_filter(&col("team"), Some(Condition::Equals(Value::text("core"))), cx);
        state.set_column_filter(&col("n"), Some(Condition::AtLeast(Value::Int(7))), cx)
    });
    let teams = with(&view, cx, |state, _| state.facet(1, "")).unwrap();
    // n >= 7 keeps rows 0 to 5: core, apps and infra twice each.
    assert_eq!(
        teams.values,
        [(Value::text("apps"), 2), (Value::text("core"), 2), (Value::text("infra"), 2)]
    );
    let n = with(&view, cx, |state, _| state.facet(2, "")).unwrap();
    assert_eq!((n.rows, n.min, n.max), (4, Value::Int(3), Value::Int(12)));
    assert!(with(&view, cx, |state, _| state.facet(9, "")).is_none());
}

#[ui::test]
fn find_moves_the_active_cell_and_wraps(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 9);
    let step = |view: &Entity<GridView>, cx: &mut VisualTestContext, back: bool| {
        with(view, cx, |state, cx| state.find_step("infra", back, cx))
    };
    // From the first cell: infra is in the team column of rows 2, 5, 8.
    assert_eq!(step(&view, cx, false), Some((Cell { row: 2, column: 1 }, 1, 3)));
    assert_eq!(step(&view, cx, false), Some((Cell { row: 5, column: 1 }, 2, 3)));
    assert_eq!(step(&view, cx, false), Some((Cell { row: 8, column: 1 }, 3, 3)));
    assert_eq!(step(&view, cx, false), Some((Cell { row: 2, column: 1 }, 1, 3)), "wraps");
    assert_eq!(step(&view, cx, true), Some((Cell { row: 8, column: 1 }, 3, 3)), "back wraps");
    assert_eq!(
        view.read_with(cx, |view, cx| view.state().read(cx).selection().active),
        Cell { row: 8, column: 1 }
    );
    assert_eq!(with(&view, cx, |state, cx| state.find_step("nowhere", false, cx)), None);
    assert_eq!(with(&view, cx, |state, cx| state.find_step("", false, cx)), None);
}

#[ui::test]
fn the_status_line_sums_the_selection_and_counts_rows(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 10);
    // Select the n column of the first four rows: 10, 9, 8, 7.
    with(&view, cx, |state, cx| {
        state.click(Cell { row: 0, column: 2 }, false, false, cx);
        state.click(Cell { row: 3, column: 2 }, true, false, cx);
    });
    let status = with(&view, cx, |state, _| state.status());
    assert_eq!((status.selection.cells, status.selection.sum), (4, Value::Int(34)));
    assert_eq!(status.selection.average, Value::Float(8.5));
    assert_eq!((status.rows.total, status.rows.matched, status.rows.filtered), (10, 10, false));
    with(&view, cx, |state, cx| {
        state.set_column_filter(&col("team"), Some(Condition::Equals(Value::text("core"))), cx)
    });
    let status = with(&view, cx, |state, _| state.status());
    assert_eq!((status.rows.total, status.rows.matched, status.rows.filtered), (10, 4, true));
    assert_eq!(status.rows.filtered_columns, [col("team")]);
}
