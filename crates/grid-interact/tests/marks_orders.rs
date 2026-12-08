// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Several batches over one cell, answered in every order with every
//! mix of saves and refusals, against a plain model of the store.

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

fn check(n: usize, order: &[usize], saved: &[bool]) {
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
    let case = format!("order {order:?}, saved {saved:?}");
    for &i in order {
        let outcome = if saved[i] { Ok(()) } else { Err(messages[i].clone()) };
        marks.settle(tickets[i], outcome);
        answered[i] = true;
        // Only a refusal of the newest batch shows; until then a cell
        // with a batch unanswered is pending.
        let expected = if answered[n - 1] && !saved[n - 1] {
            Some(Mark::Failed(messages[n - 1].as_str()))
        } else if answered.iter().any(|done| !done) {
            Some(Mark::Pending)
        } else {
            None
        };
        assert_eq!(marks.mark(RowId(1), &col(), 0), expected, "{case}, after {i}");
    }
    let put_back = marks.dismiss(RowId(1), &col());
    let expected = (!saved[n - 1]).then(|| Edit::SetCell {
        row: RowId(1),
        column: col(),
        value: Value::Int(store(saved, &answered)),
    });
    assert_eq!(put_back, expected, "{case}");
    assert!(marks.is_empty(), "{case}");
}

#[test]
fn every_answer_order_puts_back_what_the_store_holds() {
    for n in 1..=4 {
        for order in orders(n) {
            for mask in 0..1u32 << n {
                let saved: Vec<bool> = (0..n).map(|i| mask & (1 << i) != 0).collect();
                check(n, &order, &saved);
            }
        }
    }
}

#[test]
fn the_reported_order_puts_back_the_middle_save() {
    // Sends 0 to 1, 1 to 2 and 2 to 3; the middle one is saved, then
    // the first and last are refused, in either order.
    check(3, &[1, 0, 2], &[false, true, false]);
    check(3, &[1, 2, 0], &[false, true, false]);
    check(3, &[2, 0, 1], &[false, true, false]);
}
