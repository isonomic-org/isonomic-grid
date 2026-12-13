// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Columns that cannot be sorted, a fixed key that leads every sort,
//! and sorting turned off for the whole grid.

extern crate ui as gpui;

mod common;

use common::{open_table, settle};
use grid_core::*;
use grid_gpui::{AccessibleRole, AddToSort, GridState, GridView, SortAscending};
use ui::{CursorStyle, Entity, Modifiers, MouseMoveEvent, TestAppContext, VisualTestContext};

use Direction::{Ascending as Up, Descending as Down};

/// Name, Team (not sortable), N and Priority.
fn table() -> Table {
    let specs = vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("team", "Team", ColumnType::Text).sortable(false),
        ColumnSpec::new("n", "N", ColumnType::Int),
        ColumnSpec::new("priority", "Priority", ColumnType::Int),
    ];
    let mut table = Table::new(specs);
    let rows = [("b", "core", 3, 1), ("a", "apps", 1, 2), ("c", "core", 2, 1), ("d", "apps", 4, 2)];
    for (name, team, n, priority) in rows {
        let row = [Value::text(name), Value::text(team), Value::Int(n), Value::Int(priority)];
        table.push(&row).unwrap();
    }
    table
}

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    settle(cx);
    out
}

fn sort(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<(String, Direction)> {
    with(view, cx, |state, _| {
        let keys = state.query().sort.iter();
        keys.map(|key| (key.column.as_str().to_owned(), key.direction)).collect()
    })
}

fn key(column: &str, direction: Direction) -> (String, Direction) {
    (column.to_owned(), direction)
}

fn press_title(view: &Entity<GridView>, cx: &mut VisualTestContext, column: usize, shift: bool) {
    let at = view.read_with(cx, |view, _| view.header_point(column)).unwrap();
    cx.simulate_click(at, Modifiers { shift, ..Modifiers::default() });
    settle(cx);
}

fn cursor_over_title(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    column: usize,
) -> CursorStyle {
    let at = view.read_with(cx, |view, _| view.header_point(column)).unwrap();
    cx.simulate_event(MouseMoveEvent { position: at, ..Default::default() });
    settle(cx);
    view.read_with(cx, |view, cx| view.pointer_cursor(cx))
}

#[test]
fn a_query_sorting_by_a_column_that_cannot_be_sorted_is_refused() {
    let table = table();
    let query = ViewQuery { sort: vec![SortKey::new("team", Up)], ..Default::default() };
    assert!(matches!(grid_query::check(&table, &query), Err(SourceError::Unsupported(_))));
    assert!(grid_query::execute(&table, &query).is_err());
    // Grouping by it is not sorting by it.
    let grouped = ViewQuery { group_by: vec![ColumnId::new("team")], ..Default::default() };
    assert!(grid_query::execute(&table, &grouped).is_ok());
}

#[ui::test]
fn a_column_that_cannot_be_sorted_ignores_clicks_and_the_menu(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    press_title(&view, cx, 0, false);
    press_title(&view, cx, 1, false);
    press_title(&view, cx, 1, true);
    assert_eq!(sort(&view, cx), [key("name", Up)]);
    assert!(!with(&view, cx, |state, _| state.can_sort(1)));
    // The menu's entries act on the active cell's column: none sorts.
    common::click(&view, cx, 0, 1, Modifiers::default());
    cx.dispatch_action(SortAscending);
    cx.dispatch_action(AddToSort);
    settle(cx);
    assert_eq!(sort(&view, cx), [key("name", Up)]);
    // Its title takes the arrow; a sortable one the pointing hand.
    assert_eq!(cursor_over_title(&view, cx, 1), CursorStyle::Arrow);
    assert_eq!(cursor_over_title(&view, cx, 2), CursorStyle::PointingHand);
    // Asked by the host, the query is refused and the sort stays.
    let query = ViewQuery { sort: vec![SortKey::new("team", Up)], ..Default::default() };
    with(&view, cx, |state, cx| state.set_query(query, cx));
    assert_eq!(sort(&view, cx), [key("name", Up)]);
    // No sort state is told for it.
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    settle(cx);
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let team =
        nodes.iter().find(|node| node.role == AccessibleRole::ColumnHeader && node.column == 1);
    assert_eq!(team.and_then(|node| node.sorted), None);
}

#[ui::test]
fn a_fixed_key_leads_every_sort(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    with(&view, cx, |state, cx| state.set_fixed_sort(vec![SortKey::new("priority", Down)], cx));
    assert_eq!(sort(&view, cx), [key("priority", Down)]);
    press_title(&view, cx, 0, false);
    assert_eq!(sort(&view, cx), [key("priority", Down), key("name", Up)]);
    let names: Vec<String> =
        with(&view, cx, |state, _| (0..4).map(|row| state.cell_text(row, 0)).collect());
    assert_eq!(names, ["a", "d", "b", "c"]);
    press_title(&view, cx, 2, true);
    assert_eq!(sort(&view, cx), [key("priority", Down), key("name", Up), key("n", Up)]);
    // The fixed column's title neither sorts nor takes the hand.
    press_title(&view, cx, 3, false);
    press_title(&view, cx, 3, true);
    assert_eq!(sort(&view, cx), [key("priority", Down), key("name", Up), key("n", Up)]);
    assert_eq!(cursor_over_title(&view, cx, 3), CursorStyle::Arrow);
    // The titles: the fixed key is locked and unnumbered, the others
    // numbered from 1.
    let titles: Vec<String> =
        with(&view, cx, |state, _| (0..4).map(|column| state.header_text(column)).collect());
    assert_eq!(titles, ["Name ↑1", "Team", "N ↑2", "Priority ↓ (locked)"]);
    let said = with(&view, cx, |state, _| state.sort_announcement().map(str::to_owned));
    assert_eq!(
        said.as_deref(),
        Some(
            "Sorted by Priority, descending, locked, then by Name, ascending, then by N, ascending"
        )
    );
    // Clearing the sort leaves the fixed key; a host's query keeps it.
    with(&view, cx, |state, cx| state.sort(0, None, cx));
    assert_eq!(sort(&view, cx), [key("priority", Down)]);
    let query = ViewQuery { sort: vec![SortKey::new("n", Down)], ..Default::default() };
    with(&view, cx, |state, cx| state.set_query(query, cx));
    assert_eq!(sort(&view, cx), [key("priority", Down), key("n", Down)]);
    // A hidden fixed column still applies.
    with(&view, cx, |state, cx| state.hide_column(3, cx));
    assert_eq!(sort(&view, cx), [key("priority", Down), key("n", Down)]);
    // Told to assistive technology as locked.
    with(&view, cx, |state, cx| state.show_column(&ColumnId::new("priority"), 3, cx));
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    settle(cx);
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let fixed =
        nodes.iter().find(|node| node.role == AccessibleRole::ColumnHeader && node.column == 3);
    assert_eq!(fixed.map(|node| (node.sorted, node.sort_locked)), Some((Some(Down), true)));
    // Fixed keys on columns that cannot be sorted are left out.
    with(&view, cx, |state, cx| state.set_fixed_sort(vec![SortKey::new("team", Up)], cx));
    assert!(with(&view, cx, |state, _| state.fixed_sort().is_empty()));
    assert_eq!(sort(&view, cx), [key("n", Down)]);
}

#[ui::test]
fn sorting_off_for_the_grid(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    press_title(&view, cx, 0, false);
    with(&view, cx, |state, cx| state.set_sorting_enabled(false, cx));
    press_title(&view, cx, 2, false);
    press_title(&view, cx, 2, true);
    assert_eq!(sort(&view, cx), [key("name", Up)]);
    for column in 0..4 {
        assert_eq!(cursor_over_title(&view, cx, column), CursorStyle::Arrow);
    }
    with(&view, cx, |state, cx| state.set_sorting_enabled(true, cx));
    press_title(&view, cx, 2, false);
    assert_eq!(sort(&view, cx), [key("n", Up)]);
}

#[ui::test]
fn a_saved_sort_on_a_column_no_longer_sortable_is_dropped(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    let mut saved = with(&view, cx, |state, _| state.view_state());
    saved.query.sort = vec![SortKey::new("team", Up), SortKey::new("n", Down)];
    let skipped = with(&view, cx, |state, cx| state.set_view_state(&saved, cx));
    assert!(skipped.contains(&Skipped::SortKey(ColumnId::new("team"))), "{skipped:?}");
    assert_eq!(sort(&view, cx), [key("n", Down)]);
}
