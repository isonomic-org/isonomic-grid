// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Sorting by several columns: a click sorts by one column, Shift adds
//! the next key, the menu adds and removes keys, titles show each key's
//! direction and priority with an icon that a cut title keeps, and each
//! change of the sort is said to assistive technology.

extern crate ui as gpui;

mod common;

use common::{open, open_table, settle, table};
use grid_core::*;
use grid_gpui::{AccessibleRole, AddToSort, GridState, GridView, RemoveFromSort};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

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
        (state.query().sort.iter())
            .map(|key| (key.column.as_str().to_owned(), key.direction))
            .collect()
    })
}

fn key(column: &str, direction: Direction) -> (String, Direction) {
    (column.to_owned(), direction)
}

/// A press on a column's title, with Shift held or not.
fn press_title(view: &Entity<GridView>, cx: &mut VisualTestContext, column: usize, shift: bool) {
    let at = view.read_with(cx, |view, _| view.header_point(column)).unwrap();
    let modifiers = Modifiers { shift, ..Modifiers::default() };
    cx.simulate_click(at, modifiers);
    settle(cx);
}

use Direction::{Ascending as Up, Descending as Down};

#[ui::test]
fn shift_click_adds_turns_and_removes_a_key(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    press_title(&view, cx, 0, false);
    press_title(&view, cx, 1, true);
    assert_eq!(sort(&view, cx), [key("name", Up), key("team", Up)]);
    press_title(&view, cx, 1, true);
    assert_eq!(sort(&view, cx), [key("name", Up), key("team", Down)]);
    press_title(&view, cx, 1, true);
    assert_eq!(sort(&view, cx), [key("name", Up)]);
    // Shift on the only key cycles it as a plain click does.
    press_title(&view, cx, 0, true);
    assert_eq!(sort(&view, cx), [key("name", Down)]);
    press_title(&view, cx, 1, true);
    press_title(&view, cx, 2, true);
    assert_eq!(sort(&view, cx), [key("name", Down), key("team", Up), key("n", Up)]);
    // A plain click replaces every key with its column.
    press_title(&view, cx, 2, false);
    assert_eq!(sort(&view, cx), [key("n", Up)]);
    press_title(&view, cx, 2, false);
    assert_eq!(sort(&view, cx), [key("n", Down)]);
    press_title(&view, cx, 2, false);
    assert!(sort(&view, cx).is_empty());
}

#[ui::test]
fn keys_apply_in_priority_order_then_by_row_id(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 9);
    // Team ascending, then N descending; teams are apps, core, infra.
    press_title(&view, cx, 1, false);
    press_title(&view, cx, 2, true);
    press_title(&view, cx, 2, true);
    let rows: Vec<(String, String)> = with(&view, cx, |state, _| {
        (0..9).map(|row| (state.cell_text(row, 1), state.cell_text(row, 2))).collect()
    });
    let expect: Vec<(String, String)> = [
        ("apps", "8"),
        ("apps", "5"),
        ("apps", "2"),
        ("core", "9"),
        ("core", "6"),
        ("core", "3"),
        ("infra", "7"),
        ("infra", "4"),
        ("infra", "1"),
    ]
    .iter()
    .map(|(team, n)| (team.to_string(), n.to_string()))
    .collect();
    assert_eq!(rows, expect);
    // Ties after the last key break by row ID: team alone keeps each
    // team's rows in the table's order.
    press_title(&view, cx, 2, true);
    let ns: Vec<String> =
        with(&view, cx, |state, _| (0..3).map(|row| state.cell_text(row, 2)).collect());
    assert_eq!(ns, ["8", "5", "2"]);
}

#[ui::test]
fn titles_show_direction_and_priority(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    press_title(&view, cx, 2, false);
    let titles = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        with(view, cx, |state, _| {
            (0..3).map(|column| state.header_text(column)).collect::<Vec<_>>()
        })
    };
    // One key: an arrow, no number.
    assert_eq!(titles(&view, cx), ["Name", "Team", "N ↑"]);
    press_title(&view, cx, 0, true);
    press_title(&view, cx, 0, true);
    assert_eq!(titles(&view, cx), ["Name ↓2", "Team", "N ↑1"]);
    let priorities: Vec<Option<usize>> =
        with(&view, cx, |state, _| (0..3).map(|column| state.sort_priority(column)).collect());
    assert_eq!(priorities, [Some(2), None, Some(1)]);
    // Removing the first key moves the others up.
    with(&view, cx, |state, cx| state.remove_from_sort(2, cx));
    assert_eq!(titles(&view, cx), ["Name ↓", "Team", "N"]);
    assert_eq!(sort(&view, cx), [key("name", Down)]);
}

#[ui::test]
fn a_column_is_one_key_and_a_hidden_one_stays(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    let twice = ViewQuery {
        sort: vec![SortKey::new("team", Up), SortKey::new("n", Down), SortKey::new("team", Down)],
        ..Default::default()
    };
    with(&view, cx, |state, cx| state.set_query(twice, cx));
    assert_eq!(sort(&view, cx), [key("team", Up), key("n", Down)]);
    // Hiding a sorted column keeps its key in the query.
    with(&view, cx, |state, cx| state.hide_column(1, cx));
    assert_eq!(sort(&view, cx), [key("team", Up), key("n", Down)]);
    assert_eq!(with(&view, cx, |state, _| state.header_text(1)), "N ↓2");
}

#[ui::test]
fn the_menu_adds_and_removes_keys(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    press_title(&view, cx, 0, false);
    // The menu's column is the active cell's.
    common::click(&view, cx, 0, 2, Modifiers::default());
    cx.dispatch_action(AddToSort);
    settle(cx);
    assert_eq!(sort(&view, cx), [key("name", Up), key("n", Up)]);
    // Adding a key that is one already changes nothing.
    cx.dispatch_action(AddToSort);
    settle(cx);
    assert_eq!(sort(&view, cx), [key("name", Up), key("n", Up)]);
    common::click(&view, cx, 0, 0, Modifiers::default());
    cx.dispatch_action(RemoveFromSort);
    settle(cx);
    assert_eq!(sort(&view, cx), [key("n", Up)]);
}

#[ui::test]
fn each_change_of_the_sort_is_said(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    assert_eq!(with(&view, cx, |state, _| state.sort_announcement().map(str::to_owned)), None);
    press_title(&view, cx, 0, false);
    press_title(&view, cx, 2, true);
    press_title(&view, cx, 2, true);
    let said = with(&view, cx, |state, _| state.sort_announcement().map(str::to_owned));
    assert_eq!(said.as_deref(), Some("Sorted by Name, ascending, then by N, descending"));
    // A change of something else says nothing new.
    with(&view, cx, |state, cx| state.set_search("row", cx));
    let again = with(&view, cx, |state, _| state.sort_announcement().map(str::to_owned));
    assert_eq!(again, said);
    with(&view, cx, |state, cx| state.sort(0, None, cx));
    let cleared = with(&view, cx, |state, _| state.sort_announcement().map(str::to_owned));
    assert_eq!(cleared.as_deref(), Some("Sort cleared"));
}

#[ui::test]
fn every_sorted_title_tells_its_direction_and_priority(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    press_title(&view, cx, 2, false);
    press_title(&view, cx, 2, false);
    press_title(&view, cx, 0, true);
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    settle(cx);
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let heard: Vec<(String, Option<Direction>, Option<usize>)> = (nodes.iter())
        .filter(|node| node.role == AccessibleRole::ColumnHeader)
        .map(|node| (node.label.clone(), node.sorted, node.sort_priority))
        .collect();
    assert_eq!(
        heard,
        [
            ("Name".to_owned(), Some(Up), Some(2)),
            ("Team".to_owned(), None, None),
            ("N".to_owned(), Some(Down), Some(1)),
        ]
    );
}

#[ui::test]
fn a_cut_title_keeps_its_sort_mark(cx: &mut TestAppContext) {
    let mut long = table(4);
    let title = "Title ".repeat(400);
    let specs: Vec<ColumnSpec> = long
        .specs()
        .iter()
        .map(|spec| match spec.id.as_str() {
            "name" => ColumnSpec::new("name", &title, spec.ty),
            _ => spec.clone(),
        })
        .collect();
    let mut fresh = Table::new(specs);
    for row in 0..long.len() {
        let values: Vec<Value> = (0..3).map(|column| long.get(row, column)).collect();
        fresh.push(&values).unwrap();
    }
    long = fresh;
    let (view, cx) = open_table(cx, long);
    with(&view, cx, |state, cx| state.set_width(1, 0.0, cx));
    press_title(&view, cx, 0, false);
    press_title(&view, cx, 1, true);
    press_title(&view, cx, 2, true);
    common::frame(&view, cx);
    let marks = view.read_with(cx, |view, _| view.drawn_sort_marks());
    let columns: Vec<usize> = marks.iter().map(|(column, _)| *column).collect();
    assert_eq!(columns, [0, 1, 2]);
    for (column, icon) in marks {
        let cell = view.read_with(cx, |view, _| view.header_point(column)).unwrap();
        // Each icon is on its own title's row, within its column.
        assert!(icon.origin.y <= cell.y && cell.y <= icon.origin.y + icon.size.height * 2.);
        assert!(icon.size.width > ui::px(0.));
    }
    // The long title's icon is at its column's end, not past it.
    let name_icon = view.read_with(cx, |view, _| view.drawn_sort_marks())[0].1;
    let team_point = view.read_with(cx, |view, _| view.header_point(1)).unwrap();
    assert!(name_icon.origin.x < team_point.x);
}
