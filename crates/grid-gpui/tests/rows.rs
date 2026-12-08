// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Adding, deleting and moving rows, fills and the columns' rules, in
//! a headless window.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{active, click, keys, open, open_table, settle, text};
use grid_core::{
    ColumnId, ColumnSpec, ColumnType, Direction, Rule, SortKey, Table, Value, ViewQuery,
};
use grid_gpui::{GridEvent, GridState, GridView};
use grid_interact::Cell;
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

/// The first column of every row shown.
fn names(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<String> {
    let rows = with(view, cx, |state, _| state.row_count());
    (0..rows).map(|row| text(view, cx, row, 0)).collect()
}

fn refusals(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Rc<RefCell<Vec<String>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let events = seen.clone();
    let state = view.read_with(cx, |view, _| view.state().clone());
    cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &GridEvent, _| {
            if let GridEvent::Refused(why) = event {
                events.borrow_mut().push(why.clone());
            }
        })
        .detach()
    });
    seen
}

#[ui::test]
fn rows_are_inserted_deleted_and_undone_in_place(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 4);
    click(&view, cx, 1, 0, Modifiers::none());
    keys(cx, "secondary-enter");
    assert_eq!(names(&view, cx), ["row 000000", "row 000001", "", "row 000002", "row 000003"]);
    assert_eq!(active(&view, cx), Cell { row: 2, column: 0 }, "the new row is active");
    cx.simulate_input("fresh");
    keys(cx, "enter");
    assert_eq!(text(&view, cx, 2, 0), "fresh");
    click(&view, cx, 0, 0, Modifiers::none());
    keys(cx, "secondary-shift-enter");
    assert_eq!(names(&view, cx)[..2], ["".to_owned(), "row 000000".to_owned()]);

    // Delete two rows at once, then undo all three steps.
    click(&view, cx, 2, 1, Modifiers::none());
    click(&view, cx, 3, 1, Modifiers::shift());
    keys(cx, "secondary-backspace");
    assert_eq!(names(&view, cx), ["", "row 000000", "row 000002", "row 000003"]);
    keys(cx, "secondary-z");
    assert_eq!(
        names(&view, cx),
        ["", "row 000000", "row 000001", "fresh", "row 000002", "row 000003"]
    );
    keys(cx, "secondary-z");
    keys(cx, "secondary-z");
    keys(cx, "secondary-z");
    assert_eq!(names(&view, cx), ["row 000000", "row 000001", "row 000002", "row 000003"]);
    keys(cx, "secondary-shift-z");
    assert_eq!(names(&view, cx), ["row 000000", "row 000001", "", "row 000002", "row 000003"]);
}

#[ui::test]
fn a_sorted_view_shows_a_new_row_where_the_sort_puts_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    let query = ViewQuery {
        sort: vec![SortKey { column: ColumnId::new("n"), direction: Direction::Ascending }],
        ..ViewQuery::default()
    };
    with(&view, cx, |state, cx| state.set_query(query, cx));
    click(&view, cx, 0, 0, Modifiers::none());
    let id = with(&view, cx, |state, cx| state.insert_row(true, cx)).unwrap();
    assert_eq!(names(&view, cx)[3], "", "an empty number sorts last");
    assert_eq!(active(&view, cx).row, 3);
    assert_eq!(with(&view, cx, |state, _| state.row_id(3)), Some(id));
    // Rows do not move in a sorted view.
    let refused = refusals(&view, cx);
    assert!(!with(&view, cx, |state, _| state.can_move_rows()));
    keys(cx, "secondary-alt-up");
    assert_eq!(refused.borrow().len(), 1, "{:?}", refused.borrow());
}

#[ui::test]
fn rows_move_with_the_keyboard_and_the_selection_follows(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 5);
    click(&view, cx, 1, 0, Modifiers::none());
    click(&view, cx, 2, 0, Modifiers::shift());
    keys(cx, "secondary-alt-down");
    assert_eq!(
        names(&view, cx),
        ["row 000000", "row 000003", "row 000001", "row 000002", "row 000004"]
    );
    assert_eq!(active(&view, cx), Cell { row: 2, column: 0 }, "the selection moved with its rows");
    keys(cx, "secondary-alt-up");
    keys(cx, "secondary-alt-up");
    assert_eq!(
        names(&view, cx),
        ["row 000001", "row 000002", "row 000000", "row 000003", "row 000004"]
    );
    keys(cx, "secondary-alt-up");
    assert_eq!(names(&view, cx)[0], "row 000001", "the top row stays the top row");
    // To the end, by position.
    with(&view, cx, |state, cx| state.move_rows(5, cx));
    assert_eq!(
        names(&view, cx),
        ["row 000000", "row 000003", "row 000004", "row 000001", "row 000002"]
    );
    keys(cx, "secondary-alt-down");
    assert_eq!(names(&view, cx)[4], "row 000002", "the bottom stays the bottom");
    keys(cx, "secondary-z");
    keys(cx, "secondary-z");
    keys(cx, "secondary-z");
    keys(cx, "secondary-z");
    assert_eq!(
        names(&view, cx),
        ["row 000000", "row 000001", "row 000002", "row 000003", "row 000004"]
    );
}

#[ui::test]
fn fills_continue_a_series_and_copy_a_single_value(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    // Column N counts down from 6: two cells continue the step.
    click(&view, cx, 0, 2, Modifiers::none());
    click(&view, cx, 1, 2, Modifiers::shift());
    assert!(with(&view, cx, |state, cx| state.fill_to(Cell { row: 4, column: 2 }, cx)));
    assert_eq!(
        (0..6).map(|row| text(&view, cx, row, 2)).collect::<Vec<_>>(),
        ["6", "5", "4", "3", "2", "1"]
    );
    // Names go on by their number; one fill, one undo.
    click(&view, cx, 0, 0, Modifiers::none());
    click(&view, cx, 1, 0, Modifiers::shift());
    with(&view, cx, |state, cx| state.fill_to(Cell { row: 3, column: 0 }, cx));
    assert_eq!(text(&view, cx, 3, 0), "row 000003");
    // Upward, the step runs the other way.
    click(&view, cx, 4, 2, Modifiers::none());
    click(&view, cx, 5, 2, Modifiers::shift());
    with(&view, cx, |state, cx| state.fill_to(Cell { row: 2, column: 2 }, cx));
    assert_eq!(text(&view, cx, 2, 2), "4");
    // Fill down copies the top row into the selection.
    click(&view, cx, 0, 1, Modifiers::none());
    click(&view, cx, 2, 1, Modifiers::shift());
    keys(cx, "secondary-d");
    assert_eq!((0..3).map(|row| text(&view, cx, row, 1)).collect::<Vec<_>>(), ["core"; 3]);
    assert_eq!(text(&view, cx, 3, 1), "core", "the fourth row was core already");
    let selection = with(&view, cx, |state, _| state.selection().ranges.last().copied()).unwrap();
    assert_eq!(selection.rows(), (0, 2));
    // With one row selected, fill down copies the row above.
    click(&view, cx, 5, 1, Modifiers::none());
    keys(cx, "secondary-d");
    assert_eq!(text(&view, cx, 5, 1), text(&view, cx, 4, 1));
    // Fill right, from the first column of the selection.
    click(&view, cx, 0, 0, Modifiers::none());
    click(&view, cx, 0, 1, Modifiers::shift());
    keys(cx, "secondary-r");
    assert_eq!(text(&view, cx, 0, 1), "row 000000");
    keys(cx, "secondary-z");
    assert_eq!(text(&view, cx, 0, 1), "core");
}

fn ruled() -> Table {
    let specs = vec![
        ColumnSpec::new("name", "Name", ColumnType::Text).rule(Rule::Required),
        ColumnSpec::new("n", "Amount", ColumnType::Int)
            .rule(Rule::AtLeast(Value::Int(0)))
            .rule(Rule::AtMost(Value::Int(100))),
        ColumnSpec::new("code", "Code", ColumnType::Text).rule(Rule::MaxChars(3)),
    ];
    let mut table = Table::new(specs);
    for n in 0..3 {
        table.push(&[Value::text(&format!("r{n}")), Value::Int(n), Value::text("abc")]).unwrap();
    }
    table
}

#[ui::test]
fn the_columns_rules_hold_for_every_kind_of_edit(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, ruled());
    let refused = refusals(&view, cx);
    // The editor stays open with the rule's reason.
    click(&view, cx, 0, 1, Modifiers::none());
    cx.simulate_input("101");
    keys(cx, "enter");
    let error = view
        .read_with(cx, |view, cx| view.state().read(cx).editing().and_then(|e| e.error.clone()));
    assert_eq!(error.as_deref(), Some("Amount must be at most 100"));
    keys(cx, "escape");
    assert_eq!(text(&view, cx, 0, 1), "0");
    assert_eq!(
        with(&view, cx, |state, cx| state.set_cell_text(1, 1, "-1", cx)),
        Err("Amount must be at least 0".to_owned())
    );
    assert_eq!(
        with(&view, cx, |state, cx| state.set_cell_text(1, 2, "abcd", cx)),
        Err("Code takes at most 3 characters".to_owned())
    );
    // Clearing a required cell is refused, and so is the whole paste
    // that would break a rule.
    click(&view, cx, 0, 0, Modifiers::none());
    click(&view, cx, 1, 1, Modifiers::shift());
    keys(cx, "delete");
    assert_eq!(refused.borrow().last().map(String::as_str), Some("Name cannot be empty"));
    assert_eq!(text(&view, cx, 0, 0), "r0");
    click(&view, cx, 0, 1, Modifiers::none());
    with(&view, cx, |state, cx| state.paste_text("5\n500\n", cx));
    assert_eq!(refused.borrow().last().map(String::as_str), Some("Amount must be at most 100"));
    assert_eq!(text(&view, cx, 0, 1), "0", "nothing of the paste was written");
    // A new row starts empty though its name is required.
    assert!(with(&view, cx, |state, cx| state.insert_row(true, cx)).is_some());
    // Undo puts back what was there whatever the rules say.
    with(&view, cx, |state, cx| state.set_cell_text(0, 1, "7", cx)).unwrap();
    keys(cx, "secondary-z");
    keys(cx, "secondary-z");
    assert_eq!(text(&view, cx, 0, 1), "0");
}

#[ui::test]
fn read_only_cells_refuse_edits_and_their_rows_stay(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    let refused = refusals(&view, cx);
    let id = with(&view, cx, |state, _| state.row_id(1)).unwrap();
    with(&view, cx, |state, _| state.set_cell_read_only(id, &ColumnId::new("n"), true));
    assert!(!with(&view, cx, |state, _| state.is_cell_editable(1, 2)));
    assert!(with(&view, cx, |state, _| state.is_cell_editable(1, 1)));
    click(&view, cx, 1, 2, Modifiers::none());
    keys(cx, "f2");
    assert!(view.read_with(cx, |view, cx| view.state().read(cx).editing().is_none()));
    assert!(with(&view, cx, |state, cx| state.set_cell_text(1, 2, "5", cx)).is_err());
    // Clearing passes over the read-only cell; a paste onto it is refused.
    click(&view, cx, 0, 2, Modifiers::none());
    click(&view, cx, 2, 2, Modifiers::shift());
    keys(cx, "delete");
    assert_eq!(
        [text(&view, cx, 0, 2), text(&view, cx, 1, 2), text(&view, cx, 2, 2)],
        ["", "2", ""]
    );
    click(&view, cx, 1, 2, Modifiers::none());
    with(&view, cx, |state, cx| state.paste_text("9", cx));
    assert_eq!(refused.borrow().last().map(String::as_str), Some("the cell is read-only"));
    keys(cx, "secondary-backspace");
    assert_eq!(names(&view, cx).len(), 3, "a row with a read-only cell is not deleted");
    with(&view, cx, |state, _| state.set_cell_read_only(id, &ColumnId::new("n"), false));
    assert!(with(&view, cx, |state, _| state.is_cell_editable(1, 2)));
}
