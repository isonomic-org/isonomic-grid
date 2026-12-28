// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Choice columns' options: a rename keeps the option's index and is
//! one step of undo; the editor searches ten thousand options; the
//! built-in filters of several choices keep what they say.

use grid_core::{ColumnId, ColumnSpec, ColumnType, Filter, Table, Value, ViewQuery};
use grid_gpui::{GridState, MOST_LISTED};
use grid_interact::Cell;
use ui::{AppContext as _, TestAppContext};

fn table() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("one", "One", ColumnType::Choice).choices(&["Red", "Green", "Blue"]),
        ColumnSpec::new("many", "Many", ColumnType::Choices).choices(&["Red", "Green", "Blue"]),
    ]);
    for (one, many) in [(0, vec![0, 2]), (2, vec![1]), (1, vec![0, 1, 2])] {
        table.push(&[Value::Choice(one), Value::Choices(many)]).unwrap();
    }
    table.push(&[Value::Null, Value::Null]).unwrap();
    table
}

#[test]
fn renaming_an_option_keeps_its_index_and_undo_gives_the_old_label_back() {
    let mut cx = TestAppContext::single();
    let state = cx.new(|cx| GridState::new(table(), cx));
    state.update(&mut cx, |state, cx| {
        state.set_column_editing(true, cx);
        assert!(state.can_edit_columns());
        state.rename_choice(0, 0, "Crimson", cx).unwrap();
        assert_eq!(state.table().get(0, 0), Value::Choice(0), "the index stays");
        assert_eq!(state.cell_text(0, 0), "Crimson");
        state.rename_choice(1, 2, "Navy", cx).unwrap();
        assert_eq!(state.table().get(0, 1), Value::Choices(vec![0, 2]));
        assert_eq!(state.cell_text(0, 1), "Red, Navy");
        assert_eq!(state.table().get(3, 1), Value::Null, "null stays null");
        state.undo(cx);
        assert_eq!(state.cell_text(0, 1), "Red, Blue");
        state.undo(cx);
        assert_eq!(state.cell_text(0, 0), "Red");
        // Refused: a label another option has, an empty one, an index
        // past the options, a column that is not of choices.
        assert!(state.rename_choice(0, 0, "green", cx).is_err());
        assert!(state.rename_choice(0, 0, " ", cx).is_err());
        assert!(state.rename_choice(0, 9, "Teal", cx).is_err());
        state.set_column_editing(false, cx);
        assert!(state.rename_choice(0, 0, "Teal", cx).is_err(), "columns cannot change");
        assert_eq!(state.cell_text(0, 0), "Red");
    });
}

#[test]
fn the_choice_editor_searches_ten_thousand_options() {
    let labels: Vec<String> = (0..10_000).map(|n| format!("Option {n:05}")).collect();
    let names: Vec<&str> = labels.iter().map(String::as_str).collect();
    let spec = ColumnSpec::new("c", "C", ColumnType::Choice).choices(&names);
    let mut table = Table::new(vec![spec]);
    table.push(&[Value::Null]).unwrap();
    let mut cx = TestAppContext::single();
    let state = cx.new(|cx| GridState::new(table, cx));
    state.update(&mut cx, |state, cx| {
        state.click(Cell { row: 0, column: 0 }, false, false, cx);
        state.begin_edit(Some(""), cx);
        assert_eq!(state.editor_choices().len(), MOST_LISTED, "a page of the options");
        state.edit_line(|line| line.insert("09999"), cx);
        let listed = state.editor_choices();
        assert_eq!(listed.first(), Some(&(9_999, "Option 09999".to_owned())));
        assert!(state.commit_edit(cx));
        assert_eq!(state.table().get(0, 0), Value::Choice(9_999));
    });
}

#[test]
fn the_filters_of_several_choices_keep_what_they_say() {
    let mut cx = TestAppContext::single();
    let state = cx.new(|cx| GridState::new(table(), cx));
    let named = |name: &str, wanted: Vec<u32>| Filter::Named {
        column: ColumnId::new("many"),
        name: name.to_owned(),
        params: vec![Value::Choices(wanted)],
    };
    state.update(&mut cx, |state, cx| {
        let mut kept = |filter: Filter| {
            state.set_query(ViewQuery { filter: Some(filter), ..Default::default() }, cx);
            state.row_count()
        };
        assert_eq!(kept(named("has_all_of", vec![0, 2])), 2, "rows 0 and 2");
        assert_eq!(kept(named("has_any_of", vec![1])), 2, "rows 1 and 2");
        assert_eq!(kept(named("has_none_of", vec![0])), 1, "row 1; null fails");
        assert_eq!(kept(named("has_all_of", vec![])), 3, "nothing to look for: every value");
    });
}
