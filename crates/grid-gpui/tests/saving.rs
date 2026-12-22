// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Edits the host saves elsewhere and answers later: pending cells,
//! failures with their reason, rows put back, and dismissal.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{open, press_entry, settle, text};
use grid_core::{Change, ColumnId, Edit, Value};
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

fn mark(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize, column: usize) -> String {
    with(view, cx, |state, _| format!("{:?}", state.cell_mark(row, column)))
}

#[ui::test]
fn a_sent_edit_is_pending_until_the_host_says_it_is_saved(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    assert!(with(&view, cx, |state, cx| state.send_changes(cx)).is_none());
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "42", cx)).unwrap();
    let sent = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    assert!(matches!(
        sent.changes.as_slice(),
        [Change::Cell { old: Value::Int(3), new: Value::Int(42), .. }]
    ));
    assert_eq!(mark(&view, cx, 0, 2), "Some(Pending)");
    assert_eq!(mark(&view, cx, 0, 1), "None");
    assert_eq!(with(&view, cx, |state, _| state.unsaved()), 1);
    // What was sent is not handed over again.
    assert!(with(&view, cx, |state, _| state.take_changes()).is_empty());

    with(&view, cx, |state, cx| state.settle_changes(sent.ticket, Ok(()), cx));
    assert_eq!(mark(&view, cx, 0, 2), "None");
    assert_eq!(text(&view, cx, 0, 2), "42");
    assert_eq!(with(&view, cx, |state, _| state.unsaved()), 0);
    // A ticket answered twice is ignored.
    with(&view, cx, |state, cx| state.settle_changes(sent.ticket, Err("late".into()), cx));
    assert_eq!(mark(&view, cx, 0, 2), "None");
}

#[ui::test]
fn a_refused_edit_keeps_its_value_until_dismissed(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    let seen = events(&view, cx);
    with(&view, cx, |state, cx| state.set_cell_text(1, 2, "7", cx)).unwrap();
    with(&view, cx, |state, cx| state.set_cell_text(1, 2, "8", cx)).unwrap();
    let sent = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    with(&view, cx, |state, cx| state.settle_changes(sent.ticket, Err("locked".into()), cx));

    assert_eq!(mark(&view, cx, 1, 2), r#"Some(Failed("locked"))"#);
    assert_eq!(text(&view, cx, 1, 2), "8");
    assert!(seen.borrow().contains(&GridEvent::Refused("not saved: locked".into())));
    assert_eq!(with(&view, cx, |state, _| state.failure(1, 2)), Some("locked".into()));
    assert_eq!(with(&view, cx, |state, _| state.failure(1, 1)), None);
    with(&view, cx, |state, cx| state.click(Cell { row: 1, column: 2 }, false, false, cx));
    assert_eq!(with(&view, cx, |state, _| state.active_failure()), Some("locked".into()));

    // Dismissing puts back the value from before the batch, outside
    // undo and outside what the host is handed.
    assert!(!with(&view, cx, |state, cx| state.dismiss_failure(1, 1, cx)));
    assert!(with(&view, cx, |state, cx| state.dismiss_failure(1, 2, cx)));
    assert_eq!(text(&view, cx, 1, 2), "2");
    assert_eq!(mark(&view, cx, 1, 2), "None");
    assert!(with(&view, cx, |state, _| state.take_changes()).is_empty());
    assert!(with(&view, cx, |state, _| state.can_undo()));
    assert!(!with(&view, cx, |state, cx| state.dismiss_failure(1, 2, cx)));
}

#[ui::test]
fn the_menu_puts_back_the_saved_value_of_the_active_cell(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    with(&view, cx, |state, cx| state.set_cell_text(2, 0, "renamed", cx)).unwrap();
    let sent = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    with(&view, cx, |state, cx| state.settle_changes(sent.ticket, Err("no".into()), cx));
    with(&view, cx, |state, cx| state.click(Cell { row: 2, column: 0 }, false, false, cx));
    press_entry(&view, cx, (2, 0), "Put back the saved value");
    assert_eq!(text(&view, cx, 2, 0), "row 000002");
    assert_eq!(mark(&view, cx, 2, 0), "None");
}

#[ui::test]
fn rows_in_a_refused_batch_are_put_back_at_once(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 4);
    let names = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        let rows = with(view, cx, |state, _| state.row_count());
        (0..rows).map(|row| text(view, cx, row, 0)).collect::<Vec<_>>()
    };
    let before = names(&view, cx);

    // A row added, then a cell of it set, in one batch.
    with(&view, cx, |state, cx| state.click(Cell { row: 1, column: 0 }, false, false, cx));
    assert!(with(&view, cx, |state, cx| state.insert_row(true, cx)).is_some());
    with(&view, cx, |state, cx| state.set_cell_text(2, 0, "new", cx)).unwrap();
    let sent = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    assert_eq!(names(&view, cx).len(), 5);
    with(&view, cx, |state, cx| state.settle_changes(sent.ticket, Err("full".into()), cx));
    assert_eq!(names(&view, cx), before);
    assert!(with(&view, cx, |state, _| state.marks().failed_cells().is_empty()));

    // A deleted row comes back where it was.
    with(&view, cx, |state, cx| state.click(Cell { row: 2, column: 0 }, false, false, cx));
    assert_eq!(with(&view, cx, |state, cx| state.delete_rows(cx)), 1);
    let sent = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    with(&view, cx, |state, cx| state.settle_changes(sent.ticket, Err("in use".into()), cx));
    assert_eq!(names(&view, cx), before);
    // Putting rows back is not handed to the host either.
    assert!(with(&view, cx, |state, _| state.take_changes()).is_empty());
}

#[ui::test]
fn a_newer_value_from_elsewhere_replaces_a_failure(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "9", cx)).unwrap();
    with(&view, cx, |state, cx| state.set_cell_text(1, 2, "9", cx)).unwrap();
    let sent = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    with(&view, cx, |state, cx| state.settle_changes(sent.ticket, Err("stale".into()), cx));
    let row = with(&view, cx, |state, _| state.row_id(0)).unwrap();
    let edit = Edit::SetCell { row, column: ColumnId::new("n"), value: Value::Int(50) };
    with(&view, cx, |state, cx| state.receive(&[edit], 0, cx));
    assert_eq!(text(&view, cx, 0, 2), "50");
    assert_eq!(mark(&view, cx, 0, 2), "Some(Flash)");

    // The other failure is still there; dismissing every one says how many.
    assert_eq!(with(&view, cx, |state, cx| state.dismiss_failures(cx)), 1);
    assert_eq!(text(&view, cx, 1, 2), "2");
    assert_eq!(with(&view, cx, |state, cx| state.dismiss_failures(cx)), 0);
}

#[ui::test]
fn a_value_from_elsewhere_while_pending_is_what_stays(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "9", cx)).unwrap();
    let sent = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    let row = with(&view, cx, |state, _| state.row_id(0)).unwrap();
    let edit = Edit::SetCell { row, column: ColumnId::new("n"), value: Value::Int(50) };
    with(&view, cx, |state, cx| state.receive(&[edit], 0, cx));
    assert_eq!(mark(&view, cx, 0, 2), "Some(Flash)");
    // The batch sent before it is refused: no failure over the newer value.
    with(&view, cx, |state, cx| state.settle_changes(sent.ticket, Err("stale".into()), cx));
    assert_eq!(text(&view, cx, 0, 2), "50");
    assert_eq!(with(&view, cx, |state, _| state.failure(0, 2)), None);
    assert!(!with(&view, cx, |state, cx| state.dismiss_failure(0, 2, cx)));
    assert_eq!(text(&view, cx, 0, 2), "50");
    // Edited again, then refused: dismissing puts back 50.
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "7", cx)).unwrap();
    let again = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    with(&view, cx, |state, cx| state.settle_changes(again.ticket, Err("no".into()), cx));
    assert!(with(&view, cx, |state, cx| state.dismiss_failure(0, 2, cx)));
    assert_eq!(text(&view, cx, 0, 2), "50");
}

#[ui::test]
fn a_failure_dismissed_under_an_unanswered_batch_follows_its_save(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "1", cx)).unwrap();
    let first = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "2", cx)).unwrap();
    let second = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    with(&view, cx, |state, cx| state.settle_changes(second.ticket, Err("no".into()), cx));
    assert!(with(&view, cx, |state, cx| state.dismiss_failure(0, 2, cx)));
    // Nothing is saved yet: the value from before both, still pending.
    assert_eq!(text(&view, cx, 0, 2), "3");
    assert_eq!(mark(&view, cx, 0, 2), "Some(Pending)");
    with(&view, cx, |state, cx| state.settle_changes(first.ticket, Ok(()), cx));
    assert_eq!(text(&view, cx, 0, 2), "1", "the store holds the first batch");
    assert_eq!(mark(&view, cx, 0, 2), "None");
    assert!(with(&view, cx, |state, _| state.take_changes()).is_empty());
}

#[ui::test]
fn an_edit_not_sent_yet_is_not_overwritten_by_a_later_save(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "1", cx)).unwrap();
    let first = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "2", cx)).unwrap();
    let second = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    with(&view, cx, |state, cx| state.settle_changes(second.ticket, Err("no".into()), cx));
    assert!(with(&view, cx, |state, cx| state.dismiss_failure(0, 2, cx)));
    assert_eq!(text(&view, cx, 0, 2), "3");
    // Typed over, not sent yet; then the first batch is saved.
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "5", cx)).unwrap();
    with(&view, cx, |state, cx| state.settle_changes(first.ticket, Ok(()), cx));
    assert_eq!(text(&view, cx, 0, 2), "5", "the edit not sent stays");
    assert_eq!(mark(&view, cx, 0, 2), "None");
    // Sent and refused: what goes back is what the store holds, 1.
    let third = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    assert!(matches!(third.changes.as_slice(), [Change::Cell { new: Value::Int(5), .. }]));
    assert_eq!(mark(&view, cx, 0, 2), "Some(Pending)");
    with(&view, cx, |state, cx| state.settle_changes(third.ticket, Err("no".into()), cx));
    assert!(with(&view, cx, |state, cx| state.dismiss_failure(0, 2, cx)));
    assert_eq!(text(&view, cx, 0, 2), "1");
}

#[ui::test]
fn an_edit_over_a_failure_clears_it_until_sent(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "1", cx)).unwrap();
    let sent = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    with(&view, cx, |state, cx| state.settle_changes(sent.ticket, Err("no".into()), cx));
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "6", cx)).unwrap();
    assert_eq!(mark(&view, cx, 0, 2), "None");
    assert!(!with(&view, cx, |state, cx| state.dismiss_failure(0, 2, cx)));
    assert_eq!(text(&view, cx, 0, 2), "6");
    // A host that takes the changes itself saves them: no mark is left.
    assert_eq!(with(&view, cx, |state, _| state.take_changes()).len(), 1);
    assert!(with(&view, cx, |state, _| state.marks().is_empty()));
}

#[ui::test]
fn batches_are_answered_on_their_own_in_any_order(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "10", cx)).unwrap();
    let first = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    with(&view, cx, |state, cx| state.set_cell_text(1, 2, "20", cx)).unwrap();
    let second = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    assert_ne!(first.ticket, second.ticket);
    assert_eq!(with(&view, cx, |state, _| state.unsaved()), 2);

    with(&view, cx, |state, cx| state.settle_changes(second.ticket, Err("no".into()), cx));
    assert_eq!(mark(&view, cx, 0, 2), "Some(Pending)");
    assert_eq!(mark(&view, cx, 1, 2), r#"Some(Failed("no"))"#);
    with(&view, cx, |state, cx| state.settle_changes(first.ticket, Ok(()), cx));
    assert_eq!(mark(&view, cx, 0, 2), "None");
    assert_eq!(with(&view, cx, |state, _| state.unsaved()), 0);

    // Editing a failed cell again sends it again, and clears the failure.
    with(&view, cx, |state, cx| state.set_cell_text(1, 2, "21", cx)).unwrap();
    with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    assert_eq!(mark(&view, cx, 1, 2), "Some(Pending)");
}

#[ui::test]
fn undo_of_a_saved_edit_is_sent_like_any_edit(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "10", cx)).unwrap();
    let sent = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    with(&view, cx, |state, cx| state.settle_changes(sent.ticket, Ok(()), cx));
    with(&view, cx, |state, cx| state.undo(cx));
    let sent = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    assert!(matches!(
        sent.changes.as_slice(),
        [Change::Cell { old: Value::Int(10), new: Value::Int(3), .. }]
    ));
    assert_eq!(mark(&view, cx, 0, 2), "Some(Pending)");
}

#[ui::test]
fn a_refused_batch_under_a_later_saved_one_leaves_the_saved_value(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "10", cx)).unwrap();
    let first = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "20", cx)).unwrap();
    let second = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    with(&view, cx, |state, cx| state.settle_changes(first.ticket, Err("no".into()), cx));
    assert_eq!(mark(&view, cx, 0, 2), "Some(Pending)");
    with(&view, cx, |state, cx| state.settle_changes(second.ticket, Ok(()), cx));
    assert_eq!(mark(&view, cx, 0, 2), "None");
    assert!(!with(&view, cx, |state, cx| state.dismiss_failure(0, 2, cx)));
    assert_eq!(text(&view, cx, 0, 2), "20");

    // Both refused: dismissing puts back the value from before either.
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "30", cx)).unwrap();
    let first = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    with(&view, cx, |state, cx| state.set_cell_text(0, 2, "40", cx)).unwrap();
    let second = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    with(&view, cx, |state, cx| state.settle_changes(first.ticket, Err("a".into()), cx));
    with(&view, cx, |state, cx| state.settle_changes(second.ticket, Err("b".into()), cx));
    assert_eq!(with(&view, cx, |state, _| state.failure(0, 2)), Some("b".to_owned()));
    assert!(with(&view, cx, |state, cx| state.dismiss_failure(0, 2, cx)));
    assert_eq!(text(&view, cx, 0, 2), "20");
}

#[ui::test]
fn rows_put_back_clear_undo(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 4);
    with(&view, cx, |state, cx| state.click(Cell { row: 1, column: 0 }, false, false, cx));
    assert!(with(&view, cx, |state, cx| state.insert_row(true, cx)).is_some());
    let sent = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    assert!(with(&view, cx, |state, _| state.can_undo()));
    with(&view, cx, |state, cx| state.settle_changes(sent.ticket, Err("full".into()), cx));
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 4);
    assert!(!with(&view, cx, |state, _| state.can_undo()));
    assert!(!with(&view, cx, |state, _| state.can_redo()));
    let seen = events(&view, cx);
    with(&view, cx, |state, cx| state.undo(cx));
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 4);
    assert!(seen.borrow().is_empty(), "nothing to undo, nothing refused");
}

#[ui::test]
fn a_value_that_cannot_be_put_back_is_reported(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    // A failure whose stored value no longer fits the cell's column.
    let row = with(&view, cx, |state, _| state.row_id(0)).unwrap();
    let edit = Edit::SetCell { row, column: ColumnId::new("n"), value: Value::Int(10) };
    with(&view, cx, |state, _| {
        let ticket = state.marks_mut().send(&[edit], |_, _| Value::text("x"));
        state.marks_mut().settle(ticket, Err("no".into()));
    });
    let seen = events(&view, cx);
    assert!(with(&view, cx, |state, cx| state.dismiss_failure(0, 2, cx)));
    assert!(
        seen.borrow().iter().any(|event| matches!(event,
            GridEvent::Refused(why) if why.starts_with("could not put the saved value back"))),
        "{:?}",
        seen.borrow()
    );
    assert_eq!(mark(&view, cx, 0, 2), "None");
}

#[ui::test]
fn a_filter_tried_out_does_not_hide_a_failure(cx: &mut TestAppContext) {
    use grid_core::{Compare, Filter};
    let (view, cx) = open(cx, 3);
    with(&view, cx, |state, cx| state.set_cell_text(1, 2, "7", cx)).unwrap();
    let sent = with(&view, cx, |state, cx| state.send_changes(cx)).unwrap();
    with(&view, cx, |state, cx| state.settle_changes(sent.ticket, Err("locked".into()), cx));
    with(&view, cx, |state, cx| state.click(Cell { row: 1, column: 2 }, false, false, cx));
    // Read straight after each try, with no draw in between.
    let (refused, after_refused, kept, after_kept) = with(&view, cx, |state, cx| {
        let unknown = Filter::IsNull { column: ColumnId::new("gone") };
        let refused = state.set_built_filter(Some(unknown), cx);
        let after_refused = state.active_failure();
        let team = Filter::Is {
            column: ColumnId::new("team"),
            compare: Compare::Ne,
            value: Value::text("core"),
        };
        let kept = state.set_built_filter(Some(team), cx);
        (refused, after_refused, kept, state.failure(0, 2))
    });
    assert!(!refused);
    assert_eq!(after_refused, Some("locked".into()));
    assert!(kept);
    assert_eq!(after_kept, Some("locked".into()), "the row moved up with the filter");
    assert_eq!(with(&view, cx, |state, _| state.active_failure()), Some("locked".into()));
}
