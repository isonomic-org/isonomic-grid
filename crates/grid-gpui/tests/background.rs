// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Queries of a big table worked out in the background: the same rows
//! as at once, the old rows shown meanwhile, newer work cancelling
//! older, and edits made meanwhile kept.

extern crate ui as gpui;

use std::cell::RefCell;
use std::rc::Rc;

mod background_support;

use background_support::*;
use grid_core::*;
use grid_gpui::{Computing, GridEvent, GridState, PivotTable};
use ui::{Entity, TestAppContext};

#[ui::test]
fn every_query_gives_the_same_rows_in_the_background_as_at_once(cx: &mut TestAppContext) {
    let at_once = grid(cx, None);
    let behind = grid(cx, Some(1));
    for query in queries() {
        let before = result(cx, &behind);
        set(cx, &at_once, &query);
        set(cx, &behind, &query);
        assert!(!at_once.read_with(cx, |state, _| state.is_computing()));
        assert!(behind.read_with(cx, |state, _| state.is_computing()), "{query:?}");
        // Meanwhile the rows shown are the ones before.
        assert!(Rc::ptr_eq(&result(cx, &behind), &before));
        cx.run_until_parked();
        assert!(!behind.read_with(cx, |state, _| state.is_computing()));
        let (expected, got) = (rows(cx, &at_once), rows(cx, &behind));
        assert_eq!(got, expected, "{query:?}");
        assert!(result(cx, &behind).rows.len() > 1, "{query:?}");
        let text = |state: &Entity<GridState>, cx: &mut TestAppContext| {
            state.update(cx, |state, _| {
                (0..20).map(|row| state.cell_text(row, 0)).collect::<Vec<_>>()
            })
        };
        assert_eq!(text(&behind, cx), text(&at_once, cx));
    }
}

#[ui::test]
fn a_pivot_is_the_same_laid_out_in_the_background(cx: &mut TestAppContext) {
    let at_once = grid(cx, None);
    let behind = grid(cx, Some(1));
    let expected = pivot(cx, &at_once).borrow_mut().take().expect("laid out at once");
    let seen = events(cx, &behind);
    let laid = pivot(cx, &behind);
    assert!(laid.borrow().is_none(), "laid out later");
    assert!(behind.read_with(cx, |state, _| state.is_computing()));
    cx.run_until_parked();
    assert_eq!(laid.borrow_mut().take().expect("laid out"), expected);
    assert_eq!(*seen.borrow(), [Computing::Started, Computing::Finished]);
    let local = PivotTable::new(&table(), &pivot_query()).unwrap();
    assert_eq!(laid_out(&local), expected);
}

#[ui::test]
fn a_newer_query_cancels_the_older_whose_rows_never_show(cx: &mut TestAppContext) {
    let at_once = grid(cx, None);
    let behind = grid(cx, Some(1));
    let seen = events(cx, &behind);
    let shown = Rc::new(RefCell::new(Vec::new()));
    let into = shown.clone();
    cx.update(|cx| {
        cx.subscribe(&behind, move |state, event: &GridEvent, cx| {
            if *event == GridEvent::Changed {
                let first = state.update(cx, |state, _| state.result().rows.first().cloned());
                into.borrow_mut().push(first);
            }
        })
        .detach();
    });
    let queries = queries();
    let start = result(cx, &behind).rows.first().cloned();
    set(cx, &behind, &queries[0]);
    set(cx, &behind, &queries[1]);
    cx.run_until_parked();
    use Computing::*;
    assert_eq!(*seen.borrow(), [Started, Cancelled, Started, Finished]);
    set(cx, &at_once, &queries[1]);
    assert_eq!(rows(cx, &behind), rows(cx, &at_once));
    // The rows were the first ones until the newer query's came in.
    let newest = result(cx, &behind).rows.first().cloned();
    assert_eq!(*shown.borrow(), [start.clone(), start, newest]);
}

#[ui::test]
fn edits_made_meanwhile_are_kept_and_worked_out_again(cx: &mut TestAppContext) {
    let at_once = grid(cx, None);
    let behind = grid(cx, Some(1));
    let query = ViewQuery { sort: vec![sort("n", Direction::Ascending)], ..Default::default() };
    let first = table().row_id(0).unwrap();
    let doomed = table().row_id(5).unwrap();
    let edits = [
        Edit::SetCell { row: first, column: col("n"), value: Value::Int(-1_000) },
        Edit::DeleteRow { row: doomed },
    ];
    let seen = events(cx, &behind);
    set(cx, &behind, &query);
    let before = rows(cx, &behind);
    behind.update(cx, |state, cx| state.receive(&edits, 0, cx));
    // The rows shown are the old ones, less the deleted row; the edited
    // cell shows its new value.
    assert_ne!(rows(cx, &behind), before);
    let (text, gone) = behind.update(cx, |state, _| {
        let at = |state: &mut GridState, id| (0..ROWS).find(|row| state.row_id(*row) == Some(id));
        let text = at(state, first).map(|row| state.cell_text(row, 2));
        (text, at(state, doomed).is_none())
    });
    assert_eq!(text.as_deref(), Some("-1000"));
    assert!(gone);
    assert_eq!(result(cx, &behind).rows.len(), ROWS - 1);
    cx.run_until_parked();
    use Computing::*;
    assert_eq!(*seen.borrow(), [Started, Cancelled, Started, Finished]);
    set(cx, &at_once, &query);
    at_once.update(cx, |state, cx| state.receive(&edits, 0, cx));
    assert_eq!(rows(cx, &behind), rows(cx, &at_once));
    assert_eq!(behind.update(cx, |state, _| state.row_id(0)), Some(first));
}

#[ui::test]
fn a_pivot_edited_meanwhile_is_laid_out_again(cx: &mut TestAppContext) {
    let at_once = grid(cx, None);
    let behind = grid(cx, Some(1));
    let some = table().row_id(7).unwrap();
    let edits = [Edit::SetCell { row: some, column: col("n"), value: Value::Int(-95) }];
    let laid = pivot(cx, &behind);
    behind.update(cx, |state, cx| state.receive(&edits, 0, cx));
    cx.run_until_parked();
    at_once.update(cx, |state, cx| state.receive(&edits, 0, cx));
    let expected = pivot(cx, &at_once).borrow_mut().take().unwrap();
    assert_eq!(laid.borrow_mut().take().expect("laid out"), expected);
    // A newer pivot is given the place of one that waits.
    let older = pivot(cx, &behind);
    let newer = pivot(cx, &behind);
    cx.run_until_parked();
    assert!(older.borrow().as_ref().is_some_and(|text| text.contains("a newer pivot was asked")));
    assert_eq!(newer.borrow_mut().take().unwrap(), expected);
}

#[ui::test]
fn a_query_the_table_cannot_answer_is_refused_at_once(cx: &mut TestAppContext) {
    let behind = grid(cx, Some(1));
    let refused = Rc::new(RefCell::new(Vec::new()));
    let into = refused.clone();
    cx.update(|cx| {
        cx.subscribe(&behind, move |_, event: &GridEvent, _| {
            if let GridEvent::Refused(why) = event {
                into.borrow_mut().push(why.clone());
            }
        })
        .detach();
    });
    let before = behind.read_with(cx, |state, _| state.query().clone());
    let query =
        ViewQuery { sort: vec![sort("missing", Direction::Ascending)], ..Default::default() };
    set(cx, &behind, &query);
    assert_eq!(*refused.borrow(), ["unknown column"]);
    assert!(!behind.read_with(cx, |state, _| state.is_computing()));
    assert_eq!(behind.read_with(cx, |state, _| state.query().clone()), before);
}

#[ui::test]
fn below_the_threshold_queries_run_at_once(cx: &mut TestAppContext) {
    let state = grid(cx, Some(ROWS + 1));
    assert_eq!(state.read_with(cx, |state, _| state.background_rows()), Some(ROWS + 1));
    set(cx, &state, &queries()[0]);
    assert!(!state.read_with(cx, |state, _| state.is_computing()));
    // Turned on with work to do, then off again: the work is
    // cancelled and the rows are worked out at once.
    state.update(cx, |state, cx| state.set_background_rows(Some(1), cx));
    set(cx, &state, &queries()[1]);
    assert!(state.read_with(cx, |state, _| state.is_computing()));
    state.update(cx, |state, cx| state.set_background_rows(None, cx));
    assert!(!state.read_with(cx, |state, _| state.is_computing()));
    let at_once = grid(cx, None);
    set(cx, &at_once, &queries()[1]);
    assert_eq!(rows(cx, &state), rows(cx, &at_once));
    let status = state.update(cx, |state, _| state.status_text());
    assert_eq!(status.computing, None);
}

#[ui::test]
fn the_status_bar_says_while_rows_are_worked_out(cx: &mut TestAppContext) {
    let state = grid(cx, Some(1));
    set(cx, &state, &queries()[2]);
    let status = state.update(cx, |state, _| state.status_text());
    assert_eq!(status.computing.as_deref(), Some("Updating rows…"));
    cx.run_until_parked();
    assert_eq!(state.update(cx, |state, _| state.status_text()).computing, None);
}

#[ui::test]
fn a_row_added_is_made_active_at_once(cx: &mut TestAppContext) {
    let behind = grid(cx, Some(1));
    let query = ViewQuery { sort: vec![sort("name", Direction::Ascending)], ..Default::default() };
    set(cx, &behind, &query);
    cx.run_until_parked();
    behind.update(cx, |state, cx| {
        state.click(grid_interact::Cell { row: 3, column: 1 }, false, false, cx)
    });
    // The new row's empty name sorts last, far from the active row. Its
    // rows are worked out at once, so what is typed next goes in it.
    let added = behind.update(cx, |state, cx| state.insert_row(true, cx)).expect("added");
    assert!(!behind.read_with(cx, |state, _| state.is_computing()));
    let active = behind.read_with(cx, |state, _| state.selection().active);
    assert_eq!(behind.update(cx, |state, _| state.row_id(active.row)), Some(added));
    assert_eq!(active.column, 1);
    // A second row added below goes below the first, as at once.
    let second = behind.update(cx, |state, cx| state.insert_row(true, cx)).expect("added");
    cx.run_until_parked();
    let order: Vec<RowId> = behind.read_with(cx, |state, _| state.table().row_ids().to_vec());
    let at = |id| order.iter().position(|row| *row == id);
    assert_eq!(at(second), at(added).map(|at| at + 1));
}
