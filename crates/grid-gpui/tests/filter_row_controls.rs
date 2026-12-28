// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The filter row's operators, its list of choices and its date
//! picker, in a headless window.

extern crate ui as gpui;

mod common;

use common::{keys, next_frames, open_table, settle};
use grid_core::{
    ColumnId, ColumnSpec, ColumnType, Condition, ConditionKind, GridViewState, Table, Value,
};
use grid_gpui::{AccessibleRole, GridView};
use ui::test::TestQueryExt as _;
use ui::{Entity, Modifiers, Role, TestAppContext, VisualTestContext};

fn table() -> Table {
    let mut status = ColumnSpec::new("status", "Status", ColumnType::Choice);
    status.choices = vec!["open".into(), "shut".into()];
    let mut table = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        status,
        ColumnSpec::new("n", "N", ColumnType::Int),
        ColumnSpec::new("day", "Day", ColumnType::Date),
    ]);
    let rows = [("ann", 0, 5, 20_000), ("bob", 1, 9, 20_001), ("", 0, 2, 20_002), ("cy", 1, 7, 0)];
    for (name, status, n, day) in rows {
        let name = if name.is_empty() { Value::Null } else { Value::text(name) };
        table.push(&[name, Value::Choice(status), Value::Int(n), Value::Date(day)]).unwrap();
    }
    table
}

fn open(cx: &mut TestAppContext) -> (Entity<GridView>, &mut VisualTestContext) {
    let (view, cx) = open_table(cx, table());
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            for column in 0..4 {
                state.set_width(column, 14.0, cx);
            }
            state.set_filter_row(true, cx);
        })
    });
    next_frames(cx);
    settle(cx);
    (view, cx)
}

fn condition(view: &Entity<GridView>, cx: &mut VisualTestContext, id: &str) -> Option<Condition> {
    view.read_with(cx, |view, cx| {
        view.state().read(cx).column_sections(&ColumnId::new(id)).condition
    })
}

fn rows(view: &Entity<GridView>, cx: &mut VisualTestContext) -> usize {
    view.update(cx, |view, cx| view.state().update(cx, |state, _| state.row_count()))
}

/// Presses the control with the role and accessible label given.
fn press(cx: &mut VisualTestContext, role: Role, label: &str) {
    next_frames(cx);
    let at = cx.update(|window, _| {
        let found = window.find_all_by_role(role);
        found.iter().find(|node| node.label() == Some(label)).map(|node| node.bounds().center())
    });
    cx.simulate_click(at.unwrap_or_else(|| panic!("{label} is drawn")), Modifiers::none());
    settle(cx);
    next_frames(cx);
}

#[ui::test]
fn the_operator_is_chosen_from_the_control(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let offered = view.read_with(cx, |view, cx| view.filter_row_operators(2, cx));
    assert!(
        offered.contains(&ConditionKind::Greater) && !offered.contains(&ConditionKind::Contains)
    );
    let text = view.update_in(cx, |view, window, cx| view.set_filter_row_text(2, "6", window, cx));
    assert!(text);
    assert_eq!(condition(&view, cx, "n"), Some(Condition::Equals(Value::Int(6))));
    assert_eq!(rows(&view, cx), 0);

    // Through its button and menu: the field's text is read again.
    press(cx, Role::Button, "Filter N by: Equals");
    press(cx, Role::MenuItem, "Greater than");
    assert_eq!(condition(&view, cx, "n"), Some(Condition::Greater(Value::Int(6))));
    assert_eq!(rows(&view, cx), 2);
    assert_eq!(
        view.read_with(cx, |view, cx| view.filter_row_operator(2, cx)),
        Some(ConditionKind::Greater)
    );

    // Text starts with; an operator the column does not offer is refused.
    assert!(view.update(cx, |view, cx| view.set_filter_row_operator(
        0,
        ConditionKind::StartsWith,
        cx
    )));
    view.update_in(cx, |view, window, cx| view.set_filter_row_text(0, "b", window, cx));
    assert_eq!(condition(&view, cx, "name"), Some(Condition::StartsWith("b".into())));
    assert!(!view.update(cx, |view, cx| view.set_filter_row_operator(
        0,
        ConditionKind::Between,
        cx
    )));

    // One that takes no value sets the condition with no text, and the
    // field cannot be typed in.
    assert!(view.update(cx, |view, cx| view.set_filter_row_operator(
        0,
        ConditionKind::IsEmpty,
        cx
    )));
    assert_eq!(condition(&view, cx, "name"), Some(Condition::IsEmpty));
    // Cleared elsewhere, the control goes back to its first operator.
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.clear_filters(cx)));
    next_frames(cx);
    settle(cx);
    assert_eq!(
        view.read_with(cx, |view, cx| view.filter_row_operator(0, cx)),
        Some(ConditionKind::Contains)
    );
}

#[ui::test]
fn a_choice_column_has_a_list_of_its_labels(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    press(cx, Role::Button, "Filter Status");
    press(cx, Role::MenuItem, "shut");
    assert_eq!(condition(&view, cx, "status"), Some(Condition::Equals(Value::Choice(1))));
    assert_eq!(rows(&view, cx), 2);
    assert_eq!(view.read_with(cx, |view, cx| view.filter_row_text(1, cx)).as_deref(), Some("shut"));
    // Does not equal, through the same list.
    assert!(view.update(cx, |view, cx| view.set_filter_row_operator(
        1,
        ConditionKind::NotEquals,
        cx
    )));
    assert_eq!(condition(&view, cx, "status"), Some(Condition::NotEquals(Value::Choice(1))));
    press(cx, Role::Button, "Filter Status");
    press(cx, Role::MenuItem, "Any");
    assert_eq!(condition(&view, cx, "status"), None);
    assert_eq!(rows(&view, cx), 4);
    // A label the column does not have is refused.
    let set =
        view.update_in(cx, |view, window, cx| view.set_filter_row_text(1, "ajar", window, cx));
    assert!(!set);
}

#[ui::test]
fn a_date_column_has_a_date_picker(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    assert!(cx.debug_bounds("date-picker-glyph").is_some(), "the picker is drawn");
    let set = view
        .update_in(cx, |view, window, cx| view.set_filter_row_text(3, "2024-10-04", window, cx));
    assert!(set);
    assert_eq!(condition(&view, cx, "day"), Some(Condition::Equals(Value::Date(20_000))));
    assert_eq!(
        view.read_with(cx, |view, cx| view.filter_row_text(3, cx)).as_deref(),
        Some("2024-10-04")
    );
    assert!(view.update(cx, |view, cx| view.set_filter_row_operator(
        3,
        ConditionKind::AtLeast,
        cx
    )));
    assert_eq!(rows(&view, cx), 3);
    // Cleared elsewhere, the picker empties.
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.clear_filters(cx)));
    next_frames(cx);
    settle(cx);
    assert_eq!(view.read_with(cx, |view, cx| view.filter_row_text(3, cx)).as_deref(), Some(""));
}

#[ui::test]
fn the_row_sets_only_the_condition_and_keeps_the_value_list(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let id = ColumnId::new("n");
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let values = Condition::InSet(vec![Value::Int(5), Value::Int(9), Value::Int(7)]);
            state.try_column_section(&id, true, Some(values), cx).unwrap();
        })
    });
    view.update_in(cx, |view, window, cx| view.set_filter_row_text(2, "7", window, cx));
    let sections = view.read_with(cx, |view, cx| view.state().read(cx).column_sections(&id));
    assert!(sections.values.is_some(), "the value list stays");
    assert_eq!(sections.condition, Some(Condition::Equals(Value::Int(7))));
    assert_eq!(rows(&view, cx), 1);
    view.update_in(cx, |view, window, cx| view.set_filter_row_text(2, "", window, cx));
    let sections = view.read_with(cx, |view, cx| view.state().read(cx).column_sections(&id));
    assert!(sections.values.is_some() && sections.condition.is_none());
    assert_eq!(rows(&view, cx), 3);
}

#[ui::test]
fn the_row_saves_with_the_view_and_is_a_row_of_the_header(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    view.update_in(cx, |view, window, cx| view.set_filter_row_text(0, "an", window, cx));
    let saved = view.update(cx, |view, cx| view.state().update(cx, |state, _| state.view_state()));
    assert!(saved.filter_row);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.set_view_state(&GridViewState::default(), cx))
    });
    assert!(!view.read_with(cx, |view, cx| view.state().read(cx).filter_row()));
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.set_view_state(&saved, cx))
    });
    assert!(view.read_with(cx, |view, cx| view.state().read(cx).filter_row()));
    next_frames(cx);

    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    settle(cx);
    next_frames(cx);
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let filters: Vec<_> = nodes.iter().filter(|node| node.role == AccessibleRole::Filter).collect();
    assert_eq!(filters.len(), 4, "a control per column");
    assert_eq!(filters[0].label, "Filter Name");
    assert_eq!(filters[0].value, "Contains an");
    assert!(filters[0].filtered && !filters[2].filtered);
    let title = nodes.iter().find(|node| node.role == AccessibleRole::ColumnHeader).unwrap();
    assert!(filters[0].bounds.top() >= title.bounds.bottom(), "under the titles");
    keys(cx, "escape");
}

#[ui::test]
fn the_chosen_operator_saves_with_the_view(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let operator = |view: &Entity<GridView>, cx: &mut VisualTestContext, column| {
        view.read_with(cx, |view, cx| view.filter_row_operator(column, cx))
    };
    assert!(view.update(cx, |view, cx| view.set_filter_row_operator(
        2,
        ConditionKind::AtLeast,
        cx
    )));
    view.update_in(cx, |view, window, cx| view.set_filter_row_text(2, "7", window, cx));
    assert!(view.update(cx, |view, cx| view.set_filter_row_operator(
        0,
        ConditionKind::IsEmpty,
        cx
    )));
    let saved = view.update(cx, |view, cx| view.state().update(cx, |state, _| state.view_state()));
    assert_eq!(saved.filter_row_operators.len(), 2);
    assert_eq!(saved.filter_row_operators[&ColumnId::new("n")], ConditionKind::AtLeast);

    // A plain view goes back to each control's first operator.
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.set_view_state(&GridViewState::default(), cx))
    });
    settle(cx);
    assert_eq!(operator(&view, cx, 2), Some(ConditionKind::Equals));
    assert_eq!(operator(&view, cx, 0), Some(ConditionKind::Contains));

    // Restored through JSON, each control tests by its operator again.
    let text = serde_json::to_string(&saved).unwrap();
    let read: GridViewState = serde_json::from_str(&text).unwrap();
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.set_view_state(&read, cx))
    });
    next_frames(cx);
    settle(cx);
    assert_eq!(operator(&view, cx, 2), Some(ConditionKind::AtLeast));
    assert_eq!(operator(&view, cx, 0), Some(ConditionKind::IsEmpty));
    assert_eq!(condition(&view, cx, "n"), Some(Condition::AtLeast(Value::Int(7))));
    assert_eq!(condition(&view, cx, "name"), Some(Condition::IsEmpty));

    // A view saved before operators were saved reads with the first;
    // one the control does not offer, or a column the table lacks, is
    // left out.
    let old: GridViewState = serde_json::from_str(r#"{"filter_row":true}"#).unwrap();
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.set_view_state(&old, cx)));
    settle(cx);
    assert_eq!(operator(&view, cx, 2), Some(ConditionKind::Equals));
    let odd: GridViewState = serde_json::from_str(
        r#"{"filter_row_operators":{"n":"Contains","gone":"Equals","name":"StartsWith"}}"#,
    )
    .unwrap();
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.set_view_state(&odd, cx)));
    settle(cx);
    assert_eq!(operator(&view, cx, 2), Some(ConditionKind::Equals));
    assert_eq!(operator(&view, cx, 0), Some(ConditionKind::StartsWith));
    let again = view.update(cx, |view, cx| view.state().update(cx, |state, _| state.view_state()));
    assert_eq!(again.filter_row_operators.len(), 1);
}
