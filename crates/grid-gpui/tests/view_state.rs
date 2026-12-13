// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A grid's view saved and restored: columns, widths, pins, the query,
//! the filters and the active cell, against the table as it is now.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{open, open_table, settle, text};
use grid_core::{
    CellRef, ColumnFilter, ColumnId, ColumnLayout, ColumnSpec, ColumnType, Compare, Condition,
    Direction, Filter, GridViewState, RowId, Skipped, SortKey, Table, Value, ViewQuery,
};
use grid_gpui::{GridEvent, GridState, GridView};
use grid_interact::Cell;
use ui::{Entity, TestAppContext, VisualTestContext};

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    settle(cx);
    out
}

fn events(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Rc<RefCell<Vec<GridEvent>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let events = seen.clone();
    let state = view.read_with(cx, |view, _| view.state().clone());
    cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &GridEvent, _| events.borrow_mut().push(event.clone()))
            .detach()
    });
    seen
}

fn id(name: &str) -> ColumnId {
    ColumnId::new(name)
}

/// The grid's cells as text, row by row.
fn cells(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<Vec<String>> {
    let (rows, columns) = with(view, cx, |state, _| (state.row_count(), state.column_count()));
    (0..rows).map(|row| (0..columns).map(|column| text(view, cx, row, column)).collect()).collect()
}

/// Shapes a view the way a user would: moves, resizes, hides and pins
/// columns, sorts, filters and selects.
fn shape(view: &Entity<GridView>, cx: &mut VisualTestContext) {
    with(view, cx, |state, cx| {
        state.move_column(2, 0, cx);
        state.set_width(0, 6.5, cx);
        state.hide_column(2, cx);
        state.pin_columns(1, 0, cx);
        state.sort(0, Some(Direction::Ascending), cx);
        assert!(state.set_column_filter(&id("n"), Some(Condition::AtLeast(Value::Int(3))), cx));
        state.set_search("row", cx);
        state.click(Cell { row: 2, column: 1 }, false, false, cx);
    });
}

#[ui::test]
fn a_saved_view_comes_back_whole(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 9);
    shape(&view, cx);
    let saved = with(&view, cx, |state, _| state.view_state());
    assert_eq!(
        saved.columns,
        [
            ColumnLayout { column: id("n"), width: 6.5 },
            ColumnLayout { column: id("name"), width: 10.0 }
        ]
    );
    assert_eq!((saved.pinned_left, saved.pinned_right), (1, 0));
    assert_eq!(saved.column_filters, [ColumnFilter::new("n", Condition::AtLeast(Value::Int(3)))]);
    assert_eq!(saved.query.search, "row");
    let active = saved.active.clone().unwrap();
    assert_eq!(active.column, id("name"));
    let shown = cells(&view, cx);

    // Back to the table's own view, then the saved one again.
    assert!(
        with(&view, cx, |state, cx| state.set_view_state(&GridViewState::default(), cx)).is_empty()
    );
    assert_eq!(with(&view, cx, |state, _| (state.column_count(), state.row_count())), (3, 9));
    let skipped = with(&view, cx, |state, cx| state.set_view_state(&saved, cx));
    assert!(skipped.is_empty(), "{skipped:?}");
    assert_eq!(cells(&view, cx), shown);
    assert_eq!(with(&view, cx, |state, _| state.view_state()), saved);
    let row = with(&view, cx, |state, _| state.row_id(state.selection().active.row));
    assert_eq!(row, Some(active.row));
}

#[ui::test]
fn the_active_cell_is_found_by_row_id_wherever_the_row_now_is(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    let row = with(&view, cx, |state, _| state.row_id(1)).unwrap();
    let saved = GridViewState {
        query: ViewQuery {
            sort: vec![SortKey { column: id("n"), direction: Direction::Ascending }],
            ..ViewQuery::default()
        },
        active: Some(CellRef { row, column: id("team") }),
        ..GridViewState::default()
    };
    assert!(with(&view, cx, |state, cx| state.set_view_state(&saved, cx)).is_empty());
    // n counts down from 6, so sorted up the second row is fifth.
    let active = with(&view, cx, |state, _| state.selection().active);
    assert_eq!(active, Cell { row: 4, column: 1 });

    let gone = GridViewState {
        active: Some(CellRef { row: RowId(9_999), column: id("n") }),
        ..GridViewState::default()
    };
    let skipped = with(&view, cx, |state, cx| state.set_view_state(&gone, cx));
    assert_eq!(skipped, [Skipped::Active]);
    assert_eq!(with(&view, cx, |state, _| state.selection().active), Cell::default());
}

#[ui::test]
fn columns_the_table_lost_are_left_out_and_said(cx: &mut TestAppContext) {
    let mut saved = GridViewState {
        columns: vec![
            ColumnLayout { column: id("n"), width: 6.5 },
            ColumnLayout { column: id("name"), width: 10.0 },
        ],
        query: ViewQuery {
            sort: vec![SortKey { column: id("n"), direction: Direction::Ascending }],
            ..ViewQuery::default()
        },
        column_filters: vec![ColumnFilter::new("n", Condition::AtLeast(Value::Int(3)))],
        ..GridViewState::default()
    };
    saved.query.group_by = vec![id("gone")];
    saved.columns.insert(0, ColumnLayout { column: id("gone"), width: 4.0 });

    // The same rows without the N column.
    let mut fewer = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("team", "Team", ColumnType::Text),
    ]);
    for index in 0..6 {
        let team = ["core", "apps", "infra"][index % 3];
        fewer.push(&[Value::text(&format!("row {index:06}")), Value::text(team)]).unwrap();
    }
    let (other, cx) = open_table(cx, fewer);
    let skipped = with(&other, cx, |state, cx| state.set_view_state(&saved, cx));
    assert!(skipped.contains(&Skipped::Column(id("gone"))), "{skipped:?}");
    assert!(skipped.contains(&Skipped::Column(id("n"))), "{skipped:?}");
    assert!(skipped.iter().any(|s| matches!(s, Skipped::ColumnFilter(c, _) if *c == id("n"))));
    // Each lost column is said once.
    assert_eq!(skipped.iter().filter(|s| **s == Skipped::Column(id("n"))).count(), 1);
    let state = with(&other, cx, |state, _| state.view_state());
    assert_eq!(state.columns, [ColumnLayout { column: id("name"), width: 10.0 }]);
    assert!(state.query.sort.is_empty() && state.query.group_by.is_empty());
    assert!(state.column_filters.is_empty());
    assert_eq!(with(&other, cx, |state, _| state.row_count()), 6);
}

#[ui::test]
fn odd_widths_pins_and_repeats_are_made_sound(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    let saved = GridViewState {
        columns: vec![
            ColumnLayout { column: id("n"), width: f32::NAN },
            ColumnLayout { column: id("name"), width: -4.0 },
            ColumnLayout { column: id("n"), width: 30.0 },
            ColumnLayout { column: id("team"), width: f32::INFINITY },
        ],
        pinned_left: 2,
        pinned_right: usize::MAX,
        ..GridViewState::default()
    };
    assert!(with(&view, cx, |state, cx| state.set_view_state(&saved, cx)).is_empty());
    let state = with(&view, cx, |state, _| state.view_state());
    let columns: Vec<_> =
        state.columns.iter().map(|c| (c.column.as_str().to_owned(), c.width)).collect();
    // A width that is not a number starts the integer column at its
    // type's width.
    assert_eq!(
        columns,
        [("n".to_owned(), 8.0), ("name".to_owned(), 2.0), ("team".to_owned(), 10.0)]
    );
    assert_eq!((state.pinned_left, state.pinned_right), (2, 1));

    // No column it names is known: every column shows.
    let none = GridViewState {
        columns: vec![ColumnLayout { column: id("x"), width: 3.0 }],
        ..GridViewState::default()
    };
    let skipped = with(&view, cx, |state, cx| state.set_view_state(&none, cx));
    assert_eq!(skipped, [Skipped::Column(id("x"))]);
    assert_eq!(with(&view, cx, |state, _| state.column_count()), 3);
}

#[ui::test]
fn a_bare_query_filter_is_taken_as_the_filter_tree(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    let filter = Filter::Is { column: id("n"), compare: Compare::Le, value: Value::Int(2) };
    let saved = GridViewState {
        query: ViewQuery { filter: Some(filter.clone()), ..ViewQuery::default() },
        ..GridViewState::default()
    };
    assert!(with(&view, cx, |state, cx| state.set_view_state(&saved, cx)).is_empty());
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 2);
    let tree = with(&view, cx, |state, _| state.filter_tree().cloned());
    assert_eq!(tree, Some(grid_core::FilterTree::Filter(filter)));

    // A filter on a column of another type is refused and left out.
    let wrong = GridViewState {
        column_filters: vec![ColumnFilter::new("name", Condition::AtLeast(Value::Int(1)))],
        ..GridViewState::default()
    };
    let skipped = with(&view, cx, |state, cx| state.set_view_state(&wrong, cx));
    assert!(matches!(skipped.as_slice(), [Skipped::ColumnFilter(c, _)] if *c == id("name")));
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 6);
}

#[ui::test]
fn resizing_and_pinning_say_the_columns_changed(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    let seen = events(&view, cx);
    with(&view, cx, |state, cx| state.set_width(0, 14.0, cx));
    with(&view, cx, |state, cx| state.set_width(0, 14.0, cx));
    with(&view, cx, |state, cx| state.pin_columns(1, 0, cx));
    with(&view, cx, |state, cx| state.pin_columns(1, 0, cx));
    let changed = seen.borrow().iter().filter(|e| **e == GridEvent::ColumnsChanged).count();
    assert_eq!(changed, 2);

    seen.borrow_mut().clear();
    let saved = with(&view, cx, |state, _| state.view_state());
    with(&view, cx, |state, cx| state.set_view_state(&saved, cx));
    assert!(seen.borrow().contains(&GridEvent::ColumnsChanged));
    assert!(seen.borrow().contains(&GridEvent::Changed));
}

#[ui::test]
fn restoring_closes_the_editor_and_keeps_undo(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "42", cx)).unwrap();
    with(&view, cx, |state, cx| state.begin_edit(None, cx));
    assert!(with(&view, cx, |state, _| state.editing().is_some()));
    with(&view, cx, |state, cx| state.set_view_state(&GridViewState::default(), cx));
    assert!(with(&view, cx, |state, _| state.editing().is_none()));
    assert!(with(&view, cx, |state, _| state.can_undo()));
}

#[ui::test]
fn huge_widths_are_capped(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    let saved = GridViewState {
        columns: vec![
            ColumnLayout { column: id("n"), width: 1e30 },
            ColumnLayout { column: id("name"), width: f32::MAX },
        ],
        ..GridViewState::default()
    };
    assert!(with(&view, cx, |state, cx| state.set_view_state(&saved, cx)).is_empty());
    let widths: Vec<f32> =
        with(&view, cx, |state, _| state.view_state()).columns.iter().map(|c| c.width).collect();
    assert_eq!(widths, [500.0, 500.0]);
    with(&view, cx, |state, cx| state.set_width(0, 1e30, cx));
    assert_eq!(with(&view, cx, |state, _| state.view_state()).columns[0].width, 500.0);
}

#[ui::test]
fn a_filter_that_does_not_run_is_said_part_by_part(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    // Each part builds, but the tree names a column the table lacks,
    // so neither the query nor its filter alone runs.
    let saved = GridViewState {
        query: ViewQuery {
            sort: vec![SortKey { column: id("n"), direction: Direction::Ascending }],
            ..ViewQuery::default()
        },
        column_filters: vec![ColumnFilter::new("n", Condition::AtLeast(Value::Int(3)))],
        filter_tree: Some(grid_core::FilterTree::Filter(Filter::IsNull { column: id("gone") })),
        ..GridViewState::default()
    };
    let skipped = with(&view, cx, |state, cx| state.set_view_state(&saved, cx));
    assert!(matches!(skipped.first(), Some(Skipped::Query(_))), "{skipped:?}");
    assert!(
        skipped.iter().any(|s| matches!(s, Skipped::ColumnFilter(c, _) if *c == id("n"))),
        "{skipped:?}"
    );
    assert!(skipped.iter().any(|s| matches!(s, Skipped::FilterTree(_))), "{skipped:?}");
    assert_eq!(skipped.len(), 3, "{skipped:?}");
    let state = with(&view, cx, |state, _| state.view_state());
    assert!(state.column_filters.is_empty() && state.filter_tree.is_none());
    assert_eq!(state.query, ViewQuery::default());
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 6);
}

#[ui::test]
fn a_second_filter_on_a_column_is_said(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    let saved = GridViewState {
        column_filters: vec![
            ColumnFilter::new("n", Condition::AtLeast(Value::Int(3))),
            ColumnFilter::new("n", Condition::AtLeast(Value::Int(5))),
        ],
        ..GridViewState::default()
    };
    let skipped = with(&view, cx, |state, cx| state.set_view_state(&saved, cx));
    assert!(matches!(skipped.as_slice(), [Skipped::ColumnFilter(c, _)] if *c == id("n")));
    let kept = with(&view, cx, |state, _| state.view_state()).column_filters;
    assert_eq!(kept, [ColumnFilter::new("n", Condition::AtLeast(Value::Int(3)))]);
}
