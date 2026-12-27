// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A column's filter menu offers the text tests: ends with, equals in
//! any case, is null, and matching case.

extern crate ui as gpui;

mod common;

use common::{click, keys, open, settle};
use grid_core::{ColumnId, Compare, Condition, Edit, Filter, Value};
use grid_gpui::{ClearColumnFilter, GridState, GridView};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    view.update(cx, |view, cx| view.state().update(cx, f))
}

fn press(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is not drawn"));
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
    cx.simulate_click(bounds.center(), Modifiers::default());
    settle(cx);
}

fn rows(view: &Entity<GridView>, cx: &mut VisualTestContext) -> usize {
    with(view, cx, |state, _| state.row_count())
}

fn text_filter(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Option<Filter> {
    with(view, cx, |state, _| state.column_text_filter(&ColumnId::new("team")).cloned())
}

fn condition(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Option<Condition> {
    with(view, cx, |state, _| state.column_filter(&ColumnId::new("team")).cloned())
}

fn is(compare: Compare, value: &str) -> Filter {
    Filter::Is { column: ColumnId::new("team"), compare, value: Value::text(value) }
}

/// Opens the team column's menu, presses `choose`, types `typed` in
/// place of its value when given, and applies.
fn apply(cx: &mut VisualTestContext, choose: &[&'static str], typed: Option<&str>) {
    keys(cx, "alt-down");
    for selector in choose {
        press(cx, selector);
    }
    if let Some(typed) = typed {
        // What the menu read back is replaced.
        press(cx, "filter-first");
        keys(cx, "secondary-a backspace");
        cx.simulate_input(typed);
        settle(cx);
    }
    press(cx, "filter-apply");
}

#[ui::test]
fn ends_with_from_the_menu_and_back_to_a_condition(cx: &mut TestAppContext) {
    // Twelve rows: teams core, apps, infra in turn.
    let (view, cx) = open(cx, 12);
    click(&view, cx, 0, 1, Modifiers::default());
    apply(cx, &["filter-text-0"], Some("RA"));
    assert_eq!(rows(&view, cx), 4, "ends with ignores case: infra");
    assert_eq!(text_filter(&view, cx), Some(is(Compare::EndsWith, "RA")));
    assert_eq!(condition(&view, cx), None);
    assert!(with(&view, cx, |state, _| state.is_filtered(1)));

    // The checklist counts the rows the other filters keep, not this
    // test: all three teams are listed.
    keys(cx, "alt-down");
    assert_eq!(view.read_with(cx, |view, _| view.filter_menu_values()).len(), 3);
    keys(cx, "escape");

    // A condition takes the test's place.
    apply(cx, &["filter-kind-0"], Some("co"));
    assert_eq!(text_filter(&view, cx), None);
    assert_eq!(condition(&view, cx), Some(Condition::Contains("co".into())));
    assert_eq!(rows(&view, cx), 4);
}

#[ui::test]
fn match_case_and_equals_in_any_case(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    click(&view, cx, 0, 1, Modifiers::default());
    apply(cx, &["filter-kind-0", "filter-match-case"], Some("CORE"));
    assert_eq!(text_filter(&view, cx), Some(is(Compare::ContainsExact, "CORE")));
    assert_eq!(rows(&view, cx), 0, "matching case, CORE is not core");

    // Equals in any case replaces it; reopened, the menu reads it back.
    apply(cx, &["filter-text-1"], Some("Apps"));
    assert_eq!(text_filter(&view, cx), Some(is(Compare::EqIgnoringCase, "Apps")));
    assert_eq!(rows(&view, cx), 4);

    // Clearing the column clears the test.
    cx.dispatch_action(ClearColumnFilter);
    settle(cx);
    assert_eq!(text_filter(&view, cx), None);
    assert_eq!(rows(&view, cx), 12);
}

#[ui::test]
fn is_null_keeps_only_cells_with_no_value(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    let first = with(&view, cx, |state, _| state.row_id(0)).unwrap();
    let second = with(&view, cx, |state, _| state.row_id(1)).unwrap();
    let set = |row, value| Edit::SetCell { row, column: ColumnId::new("team"), value };
    with(&view, cx, |state, cx| {
        state.receive(&[set(first, Value::Null), set(second, Value::text(""))], 0, cx)
    });
    settle(cx);
    click(&view, cx, 2, 1, Modifiers::default());
    apply(cx, &["filter-text-2"], None);
    assert_eq!(text_filter(&view, cx), Some(Filter::IsNull { column: ColumnId::new("team") }));
    assert_eq!(rows(&view, cx), 1, "empty text is not null");
}
