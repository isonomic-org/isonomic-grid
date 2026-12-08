// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A column's filter menu, used with the pointer and the keyboard in a
//! headless window.

extern crate ui as gpui;

mod common;

use common::{click, keys, open, open_table, settle, text};
use grid_core::{
    ColumnId, ColumnSpec, ColumnType, Condition, DatePreset, FilterContext, Table, Value,
};
use grid_gpui::{GridState, GridView};
use ui::{Entity, Modifiers, MouseButton, MouseDownEvent, TestAppContext, VisualTestContext};

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    view.update(cx, |view, cx| view.state().update(cx, f))
}

/// Clicks the middle of the element drawn with this selector.
fn press(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is not drawn"));
    // The pointer comes to rest on it first, as a person's would.
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
    cx.simulate_click(bounds.center(), Modifiers::default());
    settle(cx);
}

fn values(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<(String, usize, bool)> {
    view.read_with(cx, |view, _| view.filter_menu_values())
}

fn rows(view: &Entity<GridView>, cx: &mut VisualTestContext) -> usize {
    with(view, cx, |state, _| state.row_count())
}

fn condition(view: &Entity<GridView>, cx: &mut VisualTestContext, id: &str) -> Option<Condition> {
    with(view, cx, |state, _| state.column_filter(&ColumnId::new(id)).cloned())
}

fn menu(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Option<usize> {
    view.read_with(cx, |view, _| view.filter_menu_column())
}

fn entry(label: &str, count: usize, checked: bool) -> (String, usize, bool) {
    (label.to_owned(), count, checked)
}

#[ui::test]
fn the_checklist_filters_by_value(cx: &mut TestAppContext) {
    // Twelve rows: teams core, apps, infra in turn; n from 12 down to 1.
    let (view, cx) = open(cx, 12);
    click(&view, cx, 0, 1, Modifiers::default());
    keys(cx, "alt-down");
    assert_eq!(menu(&view, cx), Some(1));
    assert_eq!(
        values(&view, cx),
        [entry("apps", 4, true), entry("core", 4, true), entry("infra", 4, true)]
    );

    // Unchecking one value and applying keeps the others: every value
    // but the one left out.
    press(cx, "filter-value-0");
    assert_eq!(values(&view, cx)[0], entry("apps", 4, false));
    assert_eq!(rows(&view, cx), 12, "nothing changes before the menu is applied");
    press(cx, "filter-apply");
    assert_eq!(menu(&view, cx), None);
    assert_eq!(rows(&view, cx), 8);
    assert_eq!(condition(&view, cx, "team"), Some(Condition::NotInSet(vec![Value::text("apps")])));

    // Opened again, the menu starts from the condition; Escape leaves
    // it as it was.
    keys(cx, "alt-down");
    assert_eq!(values(&view, cx)[0], entry("apps", 4, false));
    press(cx, "filter-value-1");
    keys(cx, "escape");
    assert_eq!(menu(&view, cx), None);
    assert_eq!(rows(&view, cx), 8);

    // Checking every value again is no condition at all.
    keys(cx, "alt-down");
    press(cx, "filter-all");
    assert!(values(&view, cx).iter().all(|(_, _, checked)| *checked));
    press(cx, "filter-apply");
    assert_eq!(condition(&view, cx, "team"), None);
    assert_eq!(rows(&view, cx), 12);
}

#[ui::test]
fn the_counts_follow_the_other_filters(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    // n at most 6 keeps the last six rows: two of each team.
    with(&view, cx, |state, cx| {
        state.set_column_filter(&ColumnId::new("n"), Some(Condition::AtMost(Value::Int(6))), cx)
    });
    click(&view, cx, 0, 1, Modifiers::default());
    keys(cx, "alt-down");
    assert_eq!(
        values(&view, cx),
        [entry("apps", 2, true), entry("core", 2, true), entry("infra", 2, true)]
    );

    // A needle narrows the list, not the rows.
    press(cx, "filter-needle");
    cx.simulate_input("INF");
    settle(cx);
    assert_eq!(values(&view, cx), [entry("infra", 2, true)]);
    press(cx, "filter-value-0");
    keys(cx, "enter");
    assert_eq!(rows(&view, cx), 4);
    assert_eq!(text(&view, cx, 0, 1), "core");

    // A press outside closes the menu and changes nothing.
    keys(cx, "alt-down");
    let outside = view.read_with(cx, |view, _| view.cell_bounds(3, 0)).unwrap().center();
    cx.simulate_event(MouseDownEvent {
        position: outside,
        button: MouseButton::Left,
        click_count: 1,
        ..Default::default()
    });
    settle(cx);
    assert_eq!(menu(&view, cx), None);
    assert_eq!(rows(&view, cx), 4);
}

#[ui::test]
fn typed_conditions_are_read_as_the_columns_type(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    click(&view, cx, 0, 2, Modifiers::default());
    keys(cx, "alt-down");
    // Integers offer: equals, does not equal, less, at most, greater…
    press(cx, "filter-kind-4");
    press(cx, "filter-first");
    cx.simulate_input("ten");
    settle(cx);
    assert_eq!(text(&view, cx, 0, 2), "12", "the field has the keys");
    keys(cx, "enter");
    assert_eq!(menu(&view, cx), Some(2), "a value that does not read keeps the menu open");
    assert!(view.read_with(cx, |view, _| view.filter_menu_error()).is_some());
    assert_eq!(rows(&view, cx), 12);

    keys(cx, "secondary-a backspace");
    cx.simulate_input("9");
    settle(cx);
    assert_eq!(view.read_with(cx, |view, _| view.filter_menu_error()), None, "typing clears it");
    keys(cx, "enter");
    assert_eq!(condition(&view, cx, "n"), Some(Condition::Greater(Value::Int(9))));
    assert_eq!(rows(&view, cx), 3);

    // Between takes two values; opened again the fields hold them.
    keys(cx, "alt-down");
    press(cx, "filter-kind-6");
    press(cx, "filter-first");
    keys(cx, "secondary-a backspace");
    cx.simulate_input("2");
    press(cx, "filter-second");
    cx.simulate_input("4");
    settle(cx);
    press(cx, "filter-apply");
    assert_eq!(condition(&view, cx, "n"), Some(Condition::Between(Value::Int(2), Value::Int(4))));
    assert_eq!(rows(&view, cx), 3);

    // The empty tests take no value; Clear removes the condition.
    keys(cx, "alt-down");
    press(cx, "filter-kind-8");
    assert!(cx.debug_bounds("filter-first").is_none());
    press(cx, "filter-apply");
    assert_eq!(rows(&view, cx), 0);
    keys(cx, "alt-down");
    press(cx, "filter-clear");
    assert_eq!(condition(&view, cx, "n"), None);
    assert_eq!(rows(&view, cx), 12);
}

#[ui::test]
fn date_spans_wait_for_the_day(cx: &mut TestAppContext) {
    let mut table = Table::new(vec![ColumnSpec::new("day", "Day", ColumnType::Date)]);
    for day in 100..110 {
        table.push(&[Value::Date(day)]).unwrap();
    }
    let (view, cx) = open_table(cx, table);
    keys(cx, "alt-down");
    // A date's menu offers the spans first, and today first among them.
    press(cx, "filter-kind-0");
    press(cx, "filter-preset-2");
    press(cx, "filter-apply");
    assert_eq!(menu(&view, cx), Some(0));
    assert!(view.read_with(cx, |view, _| view.filter_menu_error()).is_some());
    assert_eq!(rows(&view, cx), 10);
    keys(cx, "escape");

    with(&view, cx, |state, cx| {
        state.set_filter_context(
            FilterContext { today: 104, utc_offset_minutes: 0, week_start: 0 },
            cx,
        )
    });
    keys(cx, "alt-down");
    press(cx, "filter-kind-0");
    press(cx, "filter-preset-2");
    press(cx, "filter-apply");
    assert_eq!(condition(&view, cx, "day"), Some(Condition::Within(DatePreset::Tomorrow)));
    assert_eq!(rows(&view, cx), 1);
    assert_eq!(text(&view, cx, 0, 0), "1970-04-16");
}

#[ui::test]
fn unchecking_keeps_values_other_filters_hide(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    // Only row 0, of team core, has this name.
    let name = Condition::Contains("000000".into());
    with(&view, cx, |state, cx| state.set_column_filter(&ColumnId::new("name"), Some(name), cx));
    click(&view, cx, 0, 1, Modifiers::default());
    keys(cx, "alt-down");
    assert_eq!(values(&view, cx), [entry("core", 1, true)]);
    press(cx, "filter-value-0");
    press(cx, "filter-apply");
    assert_eq!(rows(&view, cx), 0);
    // With the name filter gone, the teams not unchecked show.
    with(&view, cx, |state, cx| state.set_column_filter(&ColumnId::new("name"), None, cx));
    assert_eq!(rows(&view, cx), 8);
    assert_eq!(condition(&view, cx, "team"), Some(Condition::NotInSet(vec![Value::text("core")])));
}

#[ui::test]
fn unchecking_keeps_values_past_the_listed_ones(cx: &mut TestAppContext) {
    // More names than the menu lists: the facet stops short of them.
    let total = grid_core::limits::MAX_FACET_VALUES + 50;
    let (view, cx) = open(cx, total);
    click(&view, cx, 0, 0, Modifiers::default());
    keys(cx, "alt-down");
    let first = values(&view, cx)[0].0.clone();
    assert!(values(&view, cx).iter().all(|(_, _, checked)| *checked));
    press(cx, "filter-value-0");
    press(cx, "filter-apply");
    // Only the one unchecked is hidden, not the names left unlisted.
    assert_eq!(rows(&view, cx), total - 1);
    assert_eq!(condition(&view, cx, "name"), Some(Condition::NotInSet(vec![Value::text(&first)])));

    // Checked again, it is no condition at all.
    keys(cx, "alt-down");
    assert_eq!(values(&view, cx)[0], entry(&first, 1, false));
    press(cx, "filter-value-0");
    press(cx, "filter-apply");
    assert_eq!(condition(&view, cx, "name"), None);
    assert_eq!(rows(&view, cx), total);

    // Starting from none checked keeps only the values checked.
    keys(cx, "alt-down");
    press(cx, "filter-all");
    assert!(values(&view, cx).iter().all(|(_, _, checked)| !*checked));
    press(cx, "filter-value-0");
    press(cx, "filter-apply");
    assert_eq!(condition(&view, cx, "name"), Some(Condition::InSet(vec![Value::text(&first)])));
    assert_eq!(rows(&view, cx), 1);
}
