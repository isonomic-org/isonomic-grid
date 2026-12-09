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
