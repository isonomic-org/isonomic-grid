// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The filter builder's text tests: ends with, equals in any case, is
//! null, and matching case.

extern crate ui as gpui;

mod common;

use common::{open, settle};
use grid_core::{ColumnId, Compare, ConditionKind, Edit, Filter, FilterTree, Value};
use grid_gpui::{BuildFilter, GridState, GridView, TextTest};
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

fn tree(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Option<FilterTree> {
    with(view, cx, |state, _| state.filter_tree().cloned())
}

fn name(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize, value: Value) {
    let id = with(view, cx, |state, _| state.row_id(row)).unwrap();
    let edit = Edit::SetCell { row: id, column: ColumnId::new("name"), value };
    with(view, cx, |state, cx| state.receive(&[edit], 0, cx));
    settle(cx);
}

/// Opens the builder with one new condition on the name column, sets
/// it with `set`, types `typed` where it takes a value, and applies it.
fn apply(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    set: impl FnOnce(&mut GridView, &mut ui::Context<GridView>),
    typed: Option<&str>,
) {
    cx.dispatch_action(BuildFilter);
    settle(cx);
    view.update(cx, |view, cx| view.builder_remove(&[0], cx));
    settle(cx);
    press(cx, "builder-add-root");
    view.update(cx, set);
    settle(cx);
    if let Some(typed) = typed {
        press(cx, "builder-first-0");
        cx.simulate_input(typed);
        settle(cx);
    }
    press(cx, "builder-apply");
}

fn only(filter: Filter) -> Option<FilterTree> {
    Some(FilterTree::Group { any: false, parts: vec![FilterTree::Filter(filter)] })
}

fn is(compare: Compare, needle: &str) -> Filter {
    Filter::Is { column: ColumnId::new("name"), compare, value: Value::text(needle) }
}

#[ui::test]
fn ends_with_and_equals_in_any_case_are_offered(cx: &mut TestAppContext) {
    // Twelve rows named "row 000000" on.
    let (view, cx) = open(cx, 12);
    apply(
        &view,
        cx,
        |view, cx| view.builder_set_text_test(&[0], TextTest::EndsWith, cx),
        Some("11"),
    );
    assert_eq!(rows(&view, cx), 1);
    assert_eq!(tree(&view, cx), only(is(Compare::EndsWith, "11")));
    // Opened again, it reads back as the same rule and applies alike.
    cx.dispatch_action(BuildFilter);
    settle(cx);
    press(cx, "builder-apply");
    assert_eq!(tree(&view, cx), only(is(Compare::EndsWith, "11")));

    name(&view, cx, 0, Value::text("Röw Zürich"));
    apply(
        &view,
        cx,
        |view, cx| view.builder_set_text_test(&[0], TextTest::EqualsIgnoringCase, cx),
        Some("row zurich"),
    );
    assert_eq!(rows(&view, cx), 1, "case and accents do not count");
    assert_eq!(tree(&view, cx), only(is(Compare::EqIgnoringCase, "row zurich")));

    // A test that needs a value is refused without one.
    apply(&view, cx, |view, cx| view.builder_set_text_test(&[0], TextTest::EndsWith, cx), None);
    assert!(
        view.read_with(cx, |view, _| view.builder_error()).is_some_and(|e| e.contains("Ends with"))
    );
}

#[ui::test]
fn is_null_keeps_only_cells_with_no_value(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    name(&view, cx, 0, Value::Null);
    name(&view, cx, 1, Value::text(""));
    apply(&view, cx, |view, cx| view.builder_set_text_test(&[0], TextTest::IsNull, cx), None);
    assert_eq!(rows(&view, cx), 1, "empty text is not null");
    assert_eq!(tree(&view, cx), only(Filter::IsNull { column: ColumnId::new("name") }));
    // A kind from the menus puts the text test away.
    apply(&view, cx, |view, cx| view.builder_set_kind(&[0], ConditionKind::IsEmpty, cx), None);
    assert_eq!(rows(&view, cx), 2, "is empty keeps both");
}

#[ui::test]
fn match_case_makes_case_and_accents_count(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    name(&view, cx, 0, Value::text("ROW special"));
    apply(&view, cx, |_, _| {}, Some("row"));
    assert_eq!(rows(&view, cx), 12, "contains ignores case");
    // The box is pressed as a person would.
    cx.dispatch_action(BuildFilter);
    settle(cx);
    press(cx, "builder-case-0");
    press(cx, "builder-apply");
    assert_eq!(rows(&view, cx), 11);
    assert_eq!(tree(&view, cx), only(is(Compare::ContainsExact, "row")));
    // Read back with the box still checked; pressed again, it goes.
    cx.dispatch_action(BuildFilter);
    settle(cx);
    press(cx, "builder-case-0");
    press(cx, "builder-apply");
    assert_eq!(rows(&view, cx), 12);

    let not = |view: &mut GridView, cx: &mut ui::Context<GridView>| {
        view.builder_set_kind(&[0], ConditionKind::NotContains, cx);
        view.builder_set_match_case(&[0], true, cx);
    };
    apply(&view, cx, not, Some("ROW"));
    assert_eq!(rows(&view, cx), 11);
    assert_eq!(tree(&view, cx), only(Filter::Not(Box::new(is(Compare::ContainsExact, "ROW")))));

    let starts = |view: &mut GridView, cx: &mut ui::Context<GridView>| {
        view.builder_set_kind(&[0], ConditionKind::StartsWith, cx);
        view.builder_set_match_case(&[0], true, cx);
    };
    apply(&view, cx, starts, Some("ROW"));
    assert_eq!(rows(&view, cx), 1);
    let ends = |view: &mut GridView, cx: &mut ui::Context<GridView>| {
        view.builder_set_text_test(&[0], TextTest::EndsWith, cx);
        view.builder_set_match_case(&[0], true, cx);
    };
    apply(&view, cx, ends, Some("SPECIAL"));
    assert_eq!(rows(&view, cx), 0);
    assert_eq!(tree(&view, cx), only(is(Compare::EndsWithExact, "SPECIAL")));

    // A kind that cannot match case does not keep the option.
    let equals = |view: &mut GridView, cx: &mut ui::Context<GridView>| {
        view.builder_set_match_case(&[0], true, cx);
        view.builder_set_kind(&[0], ConditionKind::Equals, cx);
    };
    apply(&view, cx, equals, Some("row 000003"));
    assert_eq!(rows(&view, cx), 1);
    assert!(
        matches!(tree(&view, cx), Some(FilterTree::Group { parts, .. }) if matches!(parts[0], FilterTree::Rule(_)))
    );
}
