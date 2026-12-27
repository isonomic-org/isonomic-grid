// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Changes that arrive from elsewhere: flashes on the host's clock,
//! an open editor that is not overwritten, and undo that says when
//! it cannot.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{click, keys, open, settle, text};
use grid_core::{ColumnId, Edit, Value};
use grid_gpui::{GridEvent, GridState, GridView};
use grid_interact::Mark;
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

fn mark(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    row: usize,
    column: usize,
) -> Option<String> {
    with(view, cx, |state, _| state.cell_mark(row, column).map(|mark| format!("{mark:?}")))
}

fn set_n(row: grid_core::RowId, n: i64) -> Edit {
    Edit::SetCell { row, column: ColumnId::new("n"), value: Value::Int(n) }
}

#[ui::test]
fn a_change_from_elsewhere_shows_and_flashes_until_the_clock_passes(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    let id = with(&view, cx, |state, _| state.row_id(1)).unwrap();
    with(&view, cx, |state, cx| state.receive(&[set_n(id, 42)], 1_000, cx));
    assert_eq!(text(&view, cx, 1, 2), "42");
    assert_eq!(mark(&view, cx, 1, 2).as_deref(), Some("Flash"));
    assert_eq!(mark(&view, cx, 1, 1), None, "only the changed cell flashes");
    assert_eq!(with(&view, cx, |state, _| state.next_expiry()), Some(2_000));
    assert!(with(&view, cx, |state, cx| state.tick(1_999, cx)));
    assert!(!with(&view, cx, |state, cx| state.tick(2_000, cx)));
    assert_eq!(mark(&view, cx, 1, 2), None);
    // Not a step of this view's undo.
    assert!(!with(&view, cx, |state, _| state.can_undo()));

    // A row added elsewhere flashes whole; less motion turns it off.
    let new = Edit::InsertRow { values: vec![Value::text("theirs")], before: Some(id) };
    with(&view, cx, |state, cx| state.receive(std::slice::from_ref(&new), 3_000, cx));
    assert_eq!(text(&view, cx, 1, 0), "theirs");
    assert_eq!(mark(&view, cx, 1, 2).as_deref(), Some("Flash"));
    with(&view, cx, |state, cx| state.set_flash_ms(0, cx));
    assert_eq!(mark(&view, cx, 1, 2), None);
    with(&view, cx, |state, cx| state.receive(&[new], 3_100, cx));
    assert_eq!(mark(&view, cx, 1, 0), None);
}

#[ui::test]
fn a_flash_fades_and_with_less_motion_stays_still_for_as_long(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    let id = with(&view, cx, |state, _| state.row_id(1)).unwrap();
    with(&view, cx, |state, cx| state.receive(&[set_n(id, 42)], 1_000, cx));
    let flash = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        with(view, cx, |state, cx| state.cell_flash(1, 2, cx))
    };
    assert_eq!(flash(&view, cx), Some(1.0));
    with(&view, cx, |state, cx| state.tick(1_250, cx));
    assert_eq!(flash(&view, cx), Some(0.75), "fades as its time runs out");
    // Less motion: the same flash is drawn whole and still.
    cx.update(|_, cx| cx.set_reduce_motion(true));
    assert_eq!(flash(&view, cx), Some(1.0));
    with(&view, cx, |state, cx| state.tick(1_900, cx));
    assert_eq!(flash(&view, cx), Some(1.0), "still until the same time");
    assert_eq!(mark(&view, cx, 1, 2).as_deref(), Some("Flash"));
    with(&view, cx, |state, cx| state.tick(2_000, cx));
    assert_eq!(flash(&view, cx), None, "gone when its time is up");
    // A new change restarts the fade from full; other cells stay plain.
    cx.update(|_, cx| cx.set_reduce_motion(false));
    with(&view, cx, |state, cx| state.receive(&[set_n(id, 99)], 3_000, cx));
    assert_eq!(flash(&view, cx), Some(1.0));
    assert_eq!(with(&view, cx, |state, cx| state.cell_flash(0, 2, cx)), None);
}

#[ui::test]
fn a_newer_value_is_told_for_the_editors_own_row_when_rows_move(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    let seen = events(&view, cx);
    let (first, edited) = with(&view, cx, |state, _| (state.row_id(0), state.row_id(1)));
    click(&view, cx, 1, 2, Modifiers::none());
    cx.simulate_input("7");
    settle(cx);
    // The row above goes, so the edited row moves up as its cell changes.
    let edits = [Edit::DeleteRow { row: first.unwrap() }, set_n(edited.unwrap(), 50)];
    with(&view, cx, |state, cx| state.receive(&edits, 0, cx));
    assert!(seen.borrow().iter().any(|e| matches!(e, GridEvent::Notice(_))));
}

#[ui::test]
fn an_open_editor_is_not_overwritten_and_the_user_chooses(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    let seen = events(&view, cx);
    let id = with(&view, cx, |state, _| state.row_id(0)).unwrap();
    click(&view, cx, 0, 2, Modifiers::none());
    cx.simulate_input("7");
    settle(cx);
    with(&view, cx, |state, cx| state.receive(&[set_n(id, 50)], 0, cx));
    let editing = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |view, cx| view.state().read(cx).editing().cloned())
    };
    assert_eq!(editing(&view, cx).unwrap().text(), "7", "the editor keeps the user's text");
    assert!(seen.borrow().iter().any(|e| matches!(e, GridEvent::Notice(_))));
    // The first Enter shows what arrived and keeps the editor open.
    keys(cx, "enter");
    let error = editing(&view, cx).and_then(|editing| editing.error);
    assert_eq!(
        error.as_deref(),
        Some("a newer value arrived: 50. Enter keeps yours, Escape keeps it")
    );
    assert_eq!(text(&view, cx, 0, 2), "50");
    // The second keeps the user's value.
    keys(cx, "enter");
    assert!(editing(&view, cx).is_none());
    assert_eq!(text(&view, cx, 0, 2), "7");

    // Escape keeps the newer value instead.
    click(&view, cx, 1, 2, Modifiers::none());
    cx.simulate_input("8");
    settle(cx);
    let second = with(&view, cx, |state, _| state.row_id(1)).unwrap();
    with(&view, cx, |state, cx| state.receive(&[set_n(second, 60)], 0, cx));
    keys(cx, "enter");
    keys(cx, "escape");
    assert_eq!(text(&view, cx, 1, 2), "60");
}

#[ui::test]
fn undo_says_when_a_change_elsewhere_stops_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    let seen = events(&view, cx);
    with(&view, cx, |state, cx| state.set_cell_text(1, 2, "9", cx)).unwrap();
    let id = with(&view, cx, |state, _| state.row_id(1)).unwrap();
    with(&view, cx, |state, cx| state.receive(&[Edit::DeleteRow { row: id }], 0, cx));
    keys(cx, "secondary-z");
    let refused: Vec<String> = seen
        .borrow()
        .iter()
        .filter_map(|e| if let GridEvent::Refused(why) = e { Some(why.clone()) } else { None })
        .collect();
    assert_eq!(refused.len(), 1);
    assert!(refused[0].starts_with("could not undo"), "{refused:?}");
    assert!(with(&view, cx, |state, _| state.can_undo()), "the step stays to try again");
    // Put back elsewhere, the undo goes through.
    let values = vec![Value::text("row 000001"), Value::text("apps"), Value::Int(9)];
    with(&view, cx, |state, cx| {
        state.receive(&[Edit::RestoreRow { row: id, values, before: None }], 0, cx)
    });
    keys(cx, "secondary-z");
    assert_eq!(text(&view, cx, 2, 2), "2");
}

#[ui::test]
fn pending_and_failed_marks_show_on_their_cells(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 2);
    let id = with(&view, cx, |state, _| state.row_id(0)).unwrap();
    let ticket =
        with(&view, cx, |state, _| state.marks_mut().send(&[set_n(id, 1)], |_, _| Value::Int(2)));
    assert_eq!(mark(&view, cx, 0, 2).as_deref(), Some("Pending"));
    with(&view, cx, |state, _| state.marks_mut().settle(ticket, Err("locked".into())));
    let shown =
        with(&view, cx, |state, _| state.cell_mark(0, 2).map(|m| m == Mark::Failed("locked")));
    assert_eq!(shown, Some(true));
    // The marks follow the row through a sort.
    keys(cx, "secondary-a");
    with(&view, cx, |state, cx| state.sort_by(2, cx));
    assert_eq!(mark(&view, cx, 1, 2).as_deref(), Some("Failed(\"locked\")"));
}

#[ui::test]
fn a_change_from_elsewhere_to_the_active_cell_is_said_politely(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 3);
    let id = with(&view, cx, |state, _| state.row_id(1)).unwrap();
    // The active cell is row 0, column 0: a change elsewhere is not said.
    with(&view, cx, |state, cx| state.receive(&[set_n(id, 42)], 1_000, cx));
    assert_eq!(with(&view, cx, |state, _| state.change_announcement().map(str::to_owned)), None);

    click(&view, cx, 1, 2, Modifiers::none());
    with(&view, cx, |state, cx| state.receive(&[set_n(id, 43)], 2_000, cx));
    let said = with(&view, cx, |state, _| state.change_announcement().map(str::to_owned));
    assert_eq!(said.as_deref(), Some("N is now 43"));
}

#[ui::test]
fn a_batch_from_elsewhere_is_said_by_what_it_changed(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 4);
    let said = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        with(view, cx, |state, _| state.change_announcement().map(str::to_owned))
    };
    let ids: Vec<_> =
        (0..4).map(|row| with(&view, cx, |state, _| state.row_id(row)).unwrap()).collect();
    // Away from the active cell (row 0, column 0).
    let batch = [set_n(ids[1], 7), set_n(ids[2], 8), set_n(ids[3], 9), set_n(ids[3], 10)];
    with(&view, cx, |state, cx| state.receive(&batch, 1_000, cx));
    assert_eq!(said(&view, cx).as_deref(), Some("3 cells changed"), "each cell once");

    let insert = Edit::InsertRow {
        values: vec![Value::text("new"), Value::text("core"), Value::Int(1)],
        before: None,
    };
    let batch = [insert, Edit::DeleteRow { row: ids[2] }, set_n(ids[1], 11)];
    with(&view, cx, |state, cx| state.receive(&batch, 2_000, cx));
    assert_eq!(said(&view, cx).as_deref(), Some("1 cell changed, 1 row added, 1 row removed"));

    // The active cell's own change is said by its value instead.
    click(&view, cx, 0, 2, Modifiers::none());
    let batch = [set_n(ids[0], 5), set_n(ids[1], 6)];
    with(&view, cx, |state, cx| state.receive(&batch, 3_000, cx));
    assert_eq!(said(&view, cx).as_deref(), Some("N is now 5"));
}
