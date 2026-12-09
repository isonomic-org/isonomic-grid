// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Edits faster than a big table's rows are worked out: after a few
//! restarts the work ends over the table it began with, its rows are
//! shown in step with the table, and the work starts again, so the rows
//! catch up however fast the edits come.

extern crate ui as gpui;

mod background_support;

use background_support::*;
use grid_core::*;
use grid_gpui::Computing;
use ui::TestAppContext;

fn sorted() -> ViewQuery {
    ViewQuery { sort: vec![sort("n", Direction::Ascending)], ..Default::default() }
}

#[ui::test]
fn a_stream_of_edits_does_not_keep_the_rows_from_ever_coming(cx: &mut TestAppContext) {
    let at_once = grid(cx, None);
    let behind = grid(cx, Some(1));
    set(cx, &behind, &sorted());
    set(cx, &at_once, &sorted());
    cx.run_until_parked();
    let seen = events(cx, &behind);
    let ids: Vec<RowId> = (0..6).map(|row| table().row_id(row).unwrap()).collect();
    // Six edits, none waited for.
    for (at, id) in ids.iter().enumerate() {
        let edits = [Edit::SetCell { row: *id, column: col("n"), value: Value::Int(-(at as i64)) }];
        for state in [&behind, &at_once] {
            state.update(cx, |state, cx| state.receive(&edits, 0, cx));
        }
    }
    // The first edit starts the work, the next two start it again, and
    // the rest let it run.
    let cancelled =
        |seen: &[Computing]| seen.iter().filter(|c| **c == Computing::Cancelled).count();
    assert_eq!(cancelled(&seen.borrow()), 2, "{:?}", seen.borrow());
    cx.run_until_parked();
    // It ended, was shown, ran again for the table as it is, and ended.
    assert!(!behind.read_with(cx, |state, _| state.is_computing()));
    assert_eq!(rows(cx, &behind), rows(cx, &at_once));
    let finished = seen.borrow().iter().filter(|c| **c == Computing::Finished).count();
    assert_eq!(finished, 2, "{:?}", seen.borrow());
}

#[ui::test]
fn a_read_only_table_says_so_first_while_its_rows_are_worked_out(cx: &mut TestAppContext) {
    use ui::AppContext as _;
    let plain = table();
    let specs = plain.specs().iter().cloned().map(|spec| spec.read_only(true)).collect();
    let mut locked = Table::new(specs);
    for row in 0..plain.len() {
        let values: Vec<Value> = (0..plain.specs().len()).map(|at| plain.get(row, at)).collect();
        locked.push(&values).unwrap();
    }
    let state = cx.new(|cx| grid_gpui::GridState::new(locked, cx));
    state.update(cx, |state, cx| state.set_background_rows(Some(1), cx));
    cx.run_until_parked();
    // A filter being worked out: the lasting reason is the one given.
    let filtered = ViewQuery { search: "a".into(), ..Default::default() };
    set(cx, &state, &filtered);
    assert!(state.read_with(cx, |state, _| state.is_computing()));
    assert_eq!(
        state.read_with(cx, |state, _| state.row_move_refusal()),
        Some("the table is read-only")
    );
    cx.run_until_parked();
    assert_eq!(
        state.read_with(cx, |state, _| state.row_move_refusal()),
        Some("the table is read-only")
    );
}

#[ui::test]
fn the_row_selected_stays_selected_when_rows_run_behind_are_shown(cx: &mut TestAppContext) {
    use grid_gpui::GridEvent;
    use std::{cell::RefCell, rc::Rc};
    use ui::AppContext as _;
    let behind = grid(cx, Some(1));
    set(cx, &behind, &sorted());
    cx.run_until_parked();
    behind.update(cx, |state, cx| {
        state.click(grid_interact::Cell { row: 100, column: 0 }, false, false, cx)
    });
    let chosen = behind.update(cx, |state, _| state.row_id(100)).unwrap();
    // What is selected each time a run finishes.
    let at_change: Rc<RefCell<Vec<Option<RowId>>>> = Rc::default();
    let finished = Rc::new(RefCell::new(0));
    let (into, count) = (at_change.clone(), finished.clone());
    cx.update(|cx| {
        cx.subscribe(&behind, move |state, event: &GridEvent, cx| match event {
            GridEvent::Computing(Computing::Finished) => {
                let id = state.update(cx, |state, _| state.row_id(state.selection().active.row));
                into.borrow_mut().push(id);
                *count.borrow_mut() += 1;
            }
            _ => {}
        })
        .detach();
    });
    // The six rows first in the order go last: every row after them
    // moves up by six.
    let ids: Vec<RowId> =
        (0..6).map(|row| behind.update(cx, |state, _| state.row_id(row)).unwrap()).collect();
    for (at, id) in ids.iter().enumerate() {
        let edits = [Edit::SetCell {
            row: *id,
            column: col("n"),
            value: Value::Int(1_000_000 + at as i64),
        }];
        behind.update(cx, |state, cx| state.receive(&edits, 0, cx));
    }
    cx.run_until_parked();
    assert_eq!(*finished.borrow(), 2);
    // At each finish, the rows run behind included, the row chosen was
    // the one selected, wherever it was.
    let seen = at_change.borrow().clone();
    assert!(seen.len() >= 2, "{seen:?}");
    assert!(seen.iter().all(|id| *id == Some(chosen)), "{seen:?} {chosen:?}");
}
