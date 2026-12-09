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
