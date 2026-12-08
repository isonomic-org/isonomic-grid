// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Several batches over one cell, answered in every order with every
//! mix of saves and refusals, a failure dismissed and the cell typed
//! over at every point, against a plain model of the store.

use grid_core::*;
use grid_interact::{CellMarks, Mark, Ticket};

fn col() -> ColumnId {
    ColumnId::new("a")
}

/// Every order of `0..n`.
fn orders(n: usize) -> Vec<Vec<usize>> {
    if n == 0 {
        return vec![vec![]];
    }
    let mut all = Vec::new();
    for rest in orders(n - 1) {
        for at in 0..=rest.len() {
            let mut order = rest.clone();
            order.insert(at, n - 1);
            all.push(order);
        }
    }
    all
}

/// The store applies batches in the order they were sent, so it holds
/// the value of the newest saved batch, or 0 if none was saved.
fn store(saved: &[bool], answered: &[bool]) -> i64 {
    (0..saved.len()).rev().find(|&i| answered[i] && saved[i]).map_or(0, |i| i as i64 + 1)
}

/// Sets what the cell shows from the edits marks hand back.
fn apply(edits: impl IntoIterator<Item = Edit>, shown: &mut i64) {
    for edit in edits {
        let Edit::SetCell { row: RowId(1), value: Value::Int(value), .. } = edit else {
            panic!("{edit:?}")
        };
        *shown = value;
    }
}

/// Sends `n` batches over one cell, answers them in `order` with
/// `saved` saying which are saved, tries to dismiss the cell's failure
/// after `at` answers, and, with `typed`, edits the cell here without
/// sending it after that many answers. Checks the mark after every
/// answer, that a dismissed cell shows what the store holds until it
/// is edited, that an edit not sent is never overwritten, and that
/// the cell ends showing what the store holds once everything is
/// answered and dismissed.
fn check(n: usize, order: &[usize], saved: &[bool], at: usize, typed: Option<usize>) {
    let mut marks = CellMarks::default();
    // Batch `i` sets the cell from `i` to `i + 1`.
    let tickets: Vec<Ticket> = (0..n)
        .map(|i| {
            let edit =
                Edit::SetCell { row: RowId(1), column: col(), value: Value::Int(i as i64 + 1) };
            marks.send(&[edit], move |_, _| Value::Int(i as i64))
        })
        .collect();
    let mut answered = vec![false; n];
    let messages: Vec<String> = (0..n).map(|i| format!("batch {i}")).collect();
    let case = format!("order {order:?}, saved {saved:?}, dismissed after {at}, typed {typed:?}");
    let mut shown = n as i64;
    let mut dismissed = false;
    // What the cell showed when it was typed over.
    let mut before_typed = None;
    for step in 0..=n {
        if step == at {
            let failed = answered[n - 1] && !saved[n - 1] && before_typed.is_none();
            let put_back = marks.dismiss(RowId(1), &col());
            let expected = failed.then(|| Edit::SetCell {
                row: RowId(1),
                column: col(),
                value: Value::Int(store(saved, &answered)),
            });
            assert_eq!(put_back, expected, "{case}");
            dismissed = failed;
            apply(put_back, &mut shown);
        }
        if Some(step) == typed {
            let change =
                Change::Cell { row: RowId(1), column: col(), old: Value::Int(shown), new: TYPED };
            marks.edited(&[change]);
            before_typed = Some(shown);
            shown = 100;
            dismissed = false;
        }
        let Some(&i) = order.get(step) else { break };
        let outcome = if saved[i] { Ok(()) } else { Err(messages[i].clone()) };
        let follow = marks.settle(tickets[i], outcome);
        assert!(dismissed || follow.is_empty(), "{case}: {follow:?}");
        apply(follow, &mut shown);
        answered[i] = true;
        // Only a refusal of the newest batch shows, until dismissed or
        // typed over; otherwise a cell with a batch unanswered is
        // pending.
        let failing = answered[n - 1] && !saved[n - 1] && !dismissed && before_typed.is_none();
        let expected = if failing {
            Some(Mark::Failed(messages[n - 1].as_str()))
        } else if answered.iter().any(|done| !done) {
            Some(Mark::Pending)
        } else {
            None
        };
        assert_eq!(marks.mark(RowId(1), &col(), 0), expected, "{case}, after {i}");
        if dismissed {
            assert_eq!(shown, store(saved, &answered), "{case}, after {i}");
        }
        if before_typed.is_some() {
            assert_eq!(shown, 100, "{case}, after {i}: the edit not sent stays");
        }
    }
    if let Some(before) = before_typed {
        // The edit is sent now and refused: what goes back is what the
        // store holds, however the cell looked when it was typed over.
        let edit = Edit::SetCell { row: RowId(1), column: col(), value: TYPED };
        let ticket = marks.send(&[edit], move |_, _| Value::Int(before));
        assert!(marks.settle(ticket, Err("typed".into())).is_empty(), "{case}");
        apply(marks.dismiss(RowId(1), &col()), &mut shown);
    } else if !saved[n - 1] && !dismissed {
        // Dismissed too early to have shown: dismissing now puts it right.
        apply(marks.dismiss(RowId(1), &col()), &mut shown);
    }
    assert_eq!(shown, store(saved, &answered), "{case}");
    assert!(marks.is_empty(), "{case}");
}

/// What the cell is typed over with.
const TYPED: Value = Value::Int(100);

#[test]
fn every_answer_order_and_dismissal_leaves_what_the_store_holds() {
    for n in 1..=4 {
        for order in orders(n) {
            for mask in 0..1u32 << n {
                let saved: Vec<bool> = (0..n).map(|i| mask & (1 << i) != 0).collect();
                for at in 0..=n {
                    check(n, &order, &saved, at, None);
                    for typed in 0..=n {
                        check(n, &order, &saved, at, Some(typed));
                    }
                }
            }
        }
    }
}

#[test]
fn the_reported_order_puts_back_the_middle_save() {
    // Sends 0 to 1, 1 to 2 and 2 to 3; the middle one is saved, then
    // the first and last are refused, in either order.
    check(3, &[1, 0, 2], &[false, true, false], 3, None);
    check(3, &[1, 2, 0], &[false, true, false], 3, None);
    check(3, &[2, 0, 1], &[false, true, false], 3, None);
}

#[test]
fn a_failure_dismissed_before_an_earlier_save_follows_it() {
    // 0 to 1, then 1 to 2; the second is refused and dismissed while
    // the first is unanswered, then the first is saved: the cell
    // stays pending and then shows 1.
    let mut marks = CellMarks::default();
    let set = |value| Edit::SetCell { row: RowId(1), column: col(), value: Value::Int(value) };
    let first = marks.send(&[set(1)], |_, _| Value::Int(0));
    let second = marks.send(&[set(2)], |_, _| Value::Int(1));
    assert!(marks.settle(second, Err("no".into())).is_empty());
    assert_eq!(marks.dismiss(RowId(1), &col()), Some(set(0)));
    assert_eq!(marks.mark(RowId(1), &col(), 0), Some(Mark::Pending));
    assert_eq!(marks.settle(first, Ok(())), [set(1)]);
    assert!(marks.is_empty());
    check(2, &[1, 0], &[true, false], 1, None);
}

#[test]
fn a_cell_typed_over_after_a_dismissal_keeps_its_edit() {
    // As above, but typed over before the first batch is saved: the
    // save no longer changes the cell.
    check(2, &[1, 0], &[true, false], 1, Some(1));
}
