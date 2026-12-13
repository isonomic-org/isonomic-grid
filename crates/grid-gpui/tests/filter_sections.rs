// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A column's filter holding a condition and a value list at once, by
//! the state and through its menu, in a headless window.

extern crate ui as gpui;

mod common;

use common::{click, keys, open_table, settle};
use grid_core::{ColumnId, ColumnSpec, ColumnType, Condition, Filter, Table, Value};
use grid_gpui::{GridState, GridView};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

/// Cities, one a row: Basel, Bern, Aarau, Zürich, Basel, Genf.
fn cities() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("city", "City", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    for (at, city) in ["Basel", "Bern", "Aarau", "Zürich", "Basel", "Genf"].iter().enumerate() {
        table.push(&[Value::text(city), Value::Int(at as i64)]).unwrap();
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

fn rows(view: &Entity<GridView>, cx: &mut VisualTestContext) -> usize {
    settle(cx);
    with(view, cx, |state, _| state.row_count())
}

fn press(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is not drawn"));
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
    cx.simulate_click(bounds.center(), Modifiers::default());
    settle(cx);
}

fn city() -> ColumnId {
    ColumnId::new("city")
}

fn contains_a() -> Condition {
    Condition::Contains("a".into())
}

fn basel_or_bern() -> Condition {
    Condition::InSet(vec![Value::text("Basel"), Value::text("Bern")])
}

#[ui::test]
fn a_condition_and_a_value_list_join_by_all_or_any(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, cities());
    with(&view, cx, |state, cx| state.try_column_section(&city(), false, Some(contains_a()), cx))
        .unwrap();
    assert_eq!(rows(&view, cx), 3);
    with(&view, cx, |state, cx| state.try_column_section(&city(), true, Some(basel_or_bern()), cx))
        .unwrap();
    // Contains "a" and one of Basel and Bern: the two Basel rows.
    assert_eq!(rows(&view, cx), 2);
    let sections = with(&view, cx, |state, _| state.column_sections(&city()));
    assert_eq!(sections.condition, Some(contains_a()));
    assert_eq!(sections.values, Some(basel_or_bern()));
    // In the query: a group of the column's two leaves inside the
    // top-level All.
    let filter = with(&view, cx, |state, _| state.query().filter.clone());
    match filter {
        Some(Filter::All(parts)) => match parts.as_slice() {
            [Filter::All(leaves)] => assert_eq!(leaves.len(), 2),
            other => panic!("{other:?}"),
        },
        other => panic!("{other:?}"),
    }

    // Any widens: rows with an "a", and Bern.
    with(&view, cx, |state, cx| state.set_column_matches_any(&city(), true, cx));
    assert_eq!(rows(&view, cx), 4);
    assert!(with(&view, cx, |state, _| state.column_matches_any(&city())));

    // It saves and loads with both sections and the join.
    let saved = with(&view, cx, |state, _| state.view_state());
    assert_eq!(saved.column_filters.len(), 2);
    assert_eq!(saved.column_any, [city()]);
    with(&view, cx, |state, cx| state.clear_filters(cx));
    assert_eq!(rows(&view, cx), 6);
    assert!(!with(&view, cx, |state, _| state.column_matches_any(&city())));
    let skipped = with(&view, cx, |state, cx| state.set_view_state(&saved, cx));
    assert!(skipped.is_empty(), "{skipped:?}");
    assert!(with(&view, cx, |state, _| state.column_matches_any(&city())));
    let values = with(&view, cx, |state, _| state.column_sections(&city())).values;
    assert_eq!(values, Some(basel_or_bern()));
    assert_eq!(rows(&view, cx), 4);

    // Clearing the value list leaves the condition, and the join goes.
    with(&view, cx, |state, cx| state.try_column_section(&city(), true, None, cx)).unwrap();
    assert_eq!(rows(&view, cx), 3);
    let sections = with(&view, cx, |state, _| state.column_sections(&city()));
    assert_eq!((sections.condition, sections.values), (Some(contains_a()), None));
    assert!(!with(&view, cx, |state, _| state.column_matches_any(&city())));

    // A checklist is not a condition, and the other way round.
    let wrong = with(&view, cx, |state, cx| {
        state.try_column_section(&city(), false, Some(basel_or_bern()), cx)
    });
    assert!(wrong.is_err());
}

#[ui::test]
fn sections_that_exclude_each_other_keep_no_rows(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, cities());
    click(&view, cx, 0, 0, Modifiers::default());
    with(&view, cx, |state, cx| {
        state.try_column_section(&city(), false, Some(Condition::Contains("z".into())), cx)
    })
    .unwrap();
    with(&view, cx, |state, cx| state.try_column_section(&city(), true, Some(basel_or_bern()), cx))
        .unwrap();
    assert_eq!(rows(&view, cx), 0);
    // The menu says so.
    keys(cx, "alt-down");
    assert!(cx.debug_bounds("filter-sections-none").is_some());
    keys(cx, "escape");
    // The old setter still sets one condition in place of both.
    with(&view, cx, |state, cx| state.set_column_filter(&city(), Some(contains_a()), cx));
    assert_eq!(rows(&view, cx), 3);
    assert_eq!(with(&view, cx, |state, _| state.column_sections(&city())).values, None);
}

#[ui::test]
fn the_menu_shows_each_section_and_clears_one(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, cities());
    click(&view, cx, 0, 0, Modifiers::default());
    // A condition from the menu: contains "a".
    keys(cx, "alt-down");
    assert!(cx.debug_bounds("filter-sections").is_none());
    press(cx, "filter-kind-0");
    press(cx, "filter-first");
    cx.simulate_input("a");
    settle(cx);
    press(cx, "filter-apply");
    assert_eq!(rows(&view, cx), 3);

    // Then the value list in the same menu: Aarau left out. The
    // condition stays; the query holds a group of two leaves.
    keys(cx, "alt-down");
    assert!(cx.debug_bounds("filter-section-condition").is_some());
    press(cx, "filter-kind-5");
    press(cx, "filter-value-0");
    press(cx, "filter-apply");
    assert_eq!(rows(&view, cx), 2);
    let sections = with(&view, cx, |state, _| state.column_sections(&city()));
    assert_eq!(sections.condition, Some(contains_a()));
    assert_eq!(sections.values, Some(Condition::NotInSet(vec![Value::text("Aarau")])));

    // Opened again, both sections show with the join; any widens.
    keys(cx, "alt-down");
    assert!(cx.debug_bounds("filter-section-values").is_some());
    press(cx, "filter-join-any");
    assert!(with(&view, cx, |state, _| state.column_matches_any(&city())));
    assert_eq!(rows(&view, cx), 6);
    press(cx, "filter-join-all");
    assert_eq!(rows(&view, cx), 2);

    // Clearing the values keeps the condition and the menu.
    press(cx, "filter-section-clear-values");
    assert_eq!(rows(&view, cx), 3);
    assert!(view.read_with(cx, |view, _| view.filter_menu_column()).is_some());
    assert!(cx.debug_bounds("filter-section-values").is_none());
    assert!(cx.debug_bounds("filter-section-condition").is_some());
}
