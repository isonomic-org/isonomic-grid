// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Cell marks (flashes, pending and failed edits) and the values a
//! fill continues with.

use grid_core::*;
use grid_interact::{CellMarks, Mark, continue_series};

fn col(id: &str) -> ColumnId {
    ColumnId::new(id)
}

fn cell(row: u64, column: &str, new: i64) -> Change {
    Change::Cell { row: RowId(row), column: col(column), old: Value::Null, new: Value::Int(new) }
}

#[test]
fn a_change_from_elsewhere_flashes_until_it_runs_out() {
    let mut marks = CellMarks::new(500);
    marks.flash(&[cell(1, "a", 1), Change::Inserted { row: RowId(2) }], 1_000);
    assert_eq!(marks.mark(RowId(1), &col("a"), 1_000), Some(Mark::Flash));
    assert_eq!(marks.mark(RowId(1), &col("b"), 1_000), None, "only the changed cell");
    assert_eq!(
        marks.mark(RowId(2), &col("b"), 1_200),
        Some(Mark::Flash),
        "a new row flashes whole"
    );
    assert_eq!(marks.next_expiry(), Some(1_500));
    assert!(marks.expire(1_499));
    assert_eq!(marks.mark(RowId(1), &col("a"), 1_500), None);
    assert!(!marks.expire(1_500));
    assert!(marks.is_empty());
    assert_eq!(marks.next_expiry(), None);
    // A later change starts the flash again.
    marks.flash(&[cell(1, "a", 2)], 2_000);
    marks.flash(&[cell(1, "a", 3)], 2_400);
    assert_eq!(marks.next_expiry(), Some(2_900));
}

#[test]
fn a_flash_fades_by_the_time_it_has_left() {
    let mut marks = CellMarks::new(1_000);
    marks.flash(&[cell(1, "a", 1)], 0);
    assert_eq!(marks.flash_left(RowId(1), &col("a"), 0), Some(1.0));
    assert_eq!(marks.flash_left(RowId(1), &col("a"), 250), Some(0.75));
    assert_eq!(marks.flash_left(RowId(1), &col("a"), 1_000), None, "run out");
    assert_eq!(marks.flash_left(RowId(1), &col("b"), 0), None, "not flashing");
    // A change mid-flash starts it again from full.
    marks.flash(&[cell(1, "a", 2)], 600);
    assert_eq!(marks.flash_left(RowId(1), &col("a"), 600), Some(1.0));
    // A row's flash covers each of its cells; the longer one decides.
    marks.flash(&[Change::Inserted { row: RowId(2) }], 500);
    marks.flash(&[cell(2, "a", 1)], 900);
    assert_eq!(marks.flash_left(RowId(2), &col("b"), 1_000), Some(0.5));
    assert_eq!(marks.flash_left(RowId(2), &col("a"), 1_000), Some(0.9));
    // A shorter flash time later does not make a fraction above one.
    marks.set_flash_ms(100);
    assert_eq!(marks.flash_left(RowId(2), &col("a"), 1_000), Some(1.0));
}

#[test]
fn reduced_motion_turns_flashes_off() {
    let mut marks = CellMarks::new(0);
    marks.flash(&[cell(1, "a", 1), Change::Moved { row: RowId(1), from: None, to: None }], 0);
    assert!(marks.is_empty());
    let mut marks = CellMarks::default();
    marks.flash(&[cell(1, "a", 1)], 0);
    marks.set_flash_ms(0);
    assert_eq!(marks.mark(RowId(1), &col("a"), 1), None);
    assert_eq!(marks.flash_ms(), 0);
}

#[test]
fn a_deleted_row_loses_its_marks() {
    let mut marks = CellMarks::default();
    marks.flash(&[cell(1, "a", 1)], 0);
    let edit = Edit::SetCell { row: RowId(1), column: col("b"), value: Value::Int(5) };
    let ticket = marks.send(&[edit], |_, _| Value::Int(4));
    marks.settle(ticket, Err("no".into()));
    marks.flash(&[Change::Deleted { row: RowId(1), values: vec![], before: None }], 1);
    assert!(marks.is_empty());
}

#[test]
fn an_edit_is_pending_until_answered_and_a_refusal_can_be_dismissed() {
    let mut marks = CellMarks::default();
    let set = |n| Edit::SetCell { row: RowId(1), column: col("a"), value: Value::Int(n) };
    let first = marks.send(&[set(1), set(2)], |_, _| Value::Int(0));
    let second = marks.send(&[set(3), Edit::DeleteRow { row: RowId(9) }], |_, _| Value::Int(2));
    assert_eq!(marks.mark(RowId(1), &col("a"), 0), Some(Mark::Pending));
    marks.settle(first, Ok(()));
    assert_eq!(marks.mark(RowId(1), &col("a"), 0), Some(Mark::Pending), "the second is unanswered");
    marks.settle(second, Err("the value is locked".into()));
    assert_eq!(marks.mark(RowId(1), &col("a"), 0), Some(Mark::Failed("the value is locked")));
    // Answering twice, or an unknown ticket, changes nothing.
    marks.settle(second, Ok(()));
    assert_eq!(marks.mark(RowId(1), &col("a"), 0), Some(Mark::Failed("the value is locked")));
    assert_eq!(
        marks.dismiss(RowId(1), &col("a")),
        Some(Edit::SetCell { row: RowId(1), column: col("a"), value: Value::Int(2) })
    );
    assert_eq!(marks.dismiss(RowId(1), &col("a")), None);
    assert!(marks.is_empty());
}

#[test]
fn sending_a_cell_again_clears_its_failure_and_a_failure_outranks_a_flash() {
    let mut marks = CellMarks::default();
    let set = Edit::SetCell { row: RowId(1), column: col("a"), value: Value::Int(1) };
    let ticket = marks.send(std::slice::from_ref(&set), |_, _| Value::Null);
    marks.settle(ticket, Err("refused".into()));
    marks.flash(&[cell(1, "a", 7)], 0);
    assert_eq!(marks.mark(RowId(1), &col("a"), 0), Some(Mark::Failed("refused")));
    let again = marks.send(&[set], |_, _| Value::Null);
    assert_eq!(marks.mark(RowId(1), &col("a"), 0), Some(Mark::Pending));
    marks.settle(again, Ok(()));
    assert_eq!(marks.mark(RowId(1), &col("a"), 0), Some(Mark::Flash));
}

fn ints(values: &[i64]) -> Vec<Value> {
    values.iter().map(|v| Value::Int(*v)).collect()
}

#[test]
fn a_series_goes_on_by_its_step() {
    assert_eq!(continue_series(&ints(&[1, 2]), 3), ints(&[3, 4, 5]));
    assert_eq!(continue_series(&ints(&[10, 7, 4]), 2), ints(&[1, -2]));
    assert_eq!(
        continue_series(&[Value::Date(100), Value::Date(107)], 2),
        [Value::Date(114), Value::Date(121)]
    );
    assert_eq!(
        continue_series(&[Value::Duration(5), Value::Duration(10)], 1),
        [Value::Duration(15)]
    );
    let dec = |m| Value::Decimal(Decimal { mantissa: m, scale: 2 });
    assert_eq!(continue_series(&[dec(150), dec(175)], 2), [dec(200), dec(225)]);
    assert_eq!(
        continue_series(&[Value::Float(0.1), Value::Float(0.2)], 2),
        [Value::Float(0.1 + 0.1 * 2.0), Value::Float(0.1 + 0.1 * 3.0)]
    );
    let text = |t: &str| Value::text(t);
    assert_eq!(
        continue_series(&[text("Item 1"), text("Item 2")], 2),
        [text("Item 3"), text("Item 4")]
    );
    assert_eq!(continue_series(&[text("A-008"), text("A-009")], 2), [text("A-010"), text("A-011")]);
}

#[test]
fn anything_else_repeats_the_seed() {
    assert_eq!(continue_series(&ints(&[5]), 3), ints(&[5, 5, 5]), "one value is copied");
    assert_eq!(continue_series(&ints(&[1, 2, 4]), 4), ints(&[1, 2, 4, 1]), "no constant step");
    assert_eq!(
        continue_series(&[Value::Int(1), Value::Float(2.0)], 2),
        [Value::Int(1), Value::Float(2.0)],
        "mixed types"
    );
    let text = |t: &str| Value::text(t);
    assert_eq!(continue_series(&[text("a"), text("b")], 3), [text("a"), text("b"), text("a")]);
    assert_eq!(
        continue_series(&[text("A 1"), text("B 2")], 1),
        [text("A 1")],
        "different text before the numbers"
    );
    assert_eq!(continue_series(&[Value::text("x 1"), Value::text("x 0")], 2).len(), 2);
    assert_eq!(continue_series(&[Value::Null, Value::Bool(true)], 3)[2], Value::Null);
    assert_eq!(continue_series(&[], 5), Vec::<Value>::new());
    assert_eq!(continue_series(&ints(&[1, 2]), 0), Vec::<Value>::new());
}

#[test]
fn a_series_that_would_overflow_repeats_instead() {
    let top = ints(&[i64::MAX - 1, i64::MAX]);
    assert_eq!(continue_series(&top, 2), top);
    let dates = [Value::Date(i32::MAX - 1), Value::Date(i32::MAX)];
    assert_eq!(continue_series(&dates, 1), [dates[0].clone()]);
    assert_eq!(continue_series(&[Value::Float(f64::NAN), Value::Float(1.0)], 1).len(), 1);
    let long = format!("x{}", "9".repeat(40));
    assert_eq!(continue_series(&[Value::text(&long), Value::text(&long)], 1), [Value::text(&long)]);
}

#[test]
fn rules_check_values_and_say_which_failed() {
    let spec = ColumnSpec::new("n", "Amount", ColumnType::Int)
        .rule(Rule::Required)
        .rule(Rule::AtLeast(Value::Int(0)))
        .rule(Rule::AtMost(Value::Int(10)));
    assert_eq!(validate(&spec, &Value::Int(5)), Ok(()));
    let broke = |value: Value| validate(&spec, &value).unwrap_err().rule;
    assert_eq!(broke(Value::Null), Rule::Required);
    assert_eq!(broke(Value::Int(-1)), Rule::AtLeast(Value::Int(0)));
    assert_eq!(broke(Value::Int(11)), Rule::AtMost(Value::Int(10)));
    let text = ColumnSpec::new("t", "Code", ColumnType::Text).rule(Rule::MaxChars(3));
    assert_eq!(validate(&text, &Value::text("ééé")), Ok(()), "characters, not bytes");
    assert!(validate(&text, &Value::text("abcd")).is_err());
    assert_eq!(validate(&text, &Value::Null), Ok(()), "an empty cell keeps every other rule");
    let required = ColumnSpec::new("t", "Name", ColumnType::Text).rule(Rule::Required);
    assert!(validate(&required, &Value::text("")).is_err(), "empty text is empty");

    // Edits: cells are checked; a new row's empty cells are not.
    let specs = vec![spec, text];
    let set = |value| Edit::SetCell { row: RowId(1), column: col("n"), value };
    assert!(validate_edits(&specs, &[set(Value::Int(3))]).is_ok());
    assert!(validate_edits(&specs, &[set(Value::Int(30))]).is_err());
    assert!(validate_edits(&specs, &[Edit::insert(vec![Value::Null, Value::Null])]).is_ok());
    assert!(validate_edits(&specs, &[Edit::insert(vec![Value::Int(99)])]).is_err());
    let restore = Edit::RestoreRow { row: RowId(1), values: vec![Value::Int(99)], before: None };
    assert!(validate_edits(&specs, &[restore]).is_ok(), "undo puts back what was there");
}

#[test]
fn failed_cells_and_unanswered_tickets_are_counted() {
    let mut marks = CellMarks::default();
    let set = |row: u64, column: &str| Edit::SetCell {
        row: RowId(row),
        column: col(column),
        value: Value::Int(1),
    };
    let first = marks.send(&[set(1, "a"), set(2, "a")], |_, _| Value::Int(0));
    let second = marks.send(&[set(3, "b")], |_, _| Value::Int(0));
    assert_eq!(marks.unanswered(), 2);
    marks.settle(first, Err("no".into()));
    marks.settle(second, Ok(()));
    assert_eq!(marks.unanswered(), 0);
    let mut failed = marks.failed_cells();
    failed.sort();
    assert_eq!(failed, [(RowId(1), col("a")), (RowId(2), col("a"))]);
    marks.forget(RowId(1));
    assert_eq!(marks.failed_cells(), [(RowId(2), col("a"))]);
}

fn set(row: u64, value: i64) -> Edit {
    Edit::SetCell { row: RowId(row), column: col("a"), value: Value::Int(value) }
}

/// Sends a cell from `from` to `to`.
fn send(marks: &mut CellMarks, from: i64, to: i64) -> grid_interact::Ticket {
    marks.send(&[set(1, to)], |_, _| Value::Int(from))
}

fn put_back(marks: &mut CellMarks) -> Option<Edit> {
    marks.dismiss(RowId(1), &col("a"))
}

#[test]
fn a_refusal_under_a_later_save_leaves_no_failure() {
    // Refused first, then the later batch is saved: the store holds 2.
    let mut marks = CellMarks::default();
    let (first, second) = (send(&mut marks, 0, 1), send(&mut marks, 1, 2));
    marks.settle(first, Err("no".into()));
    assert_eq!(marks.mark(RowId(1), &col("a"), 0), Some(Mark::Pending));
    marks.settle(second, Ok(()));
    assert_eq!(put_back(&mut marks), None);
    assert!(marks.is_empty());
    // Saved first, refused after: still 2.
    let (first, second) = (send(&mut marks, 0, 1), send(&mut marks, 1, 2));
    marks.settle(second, Ok(()));
    marks.settle(first, Err("no".into()));
    assert_eq!(put_back(&mut marks), None);
    assert!(marks.is_empty());
}

#[test]
fn two_refused_batches_put_back_what_the_store_holds() {
    // The first refusal hands its old value on to the later batch.
    let mut marks = CellMarks::default();
    let (first, second) = (send(&mut marks, 0, 1), send(&mut marks, 1, 2));
    marks.settle(first, Err("first".into()));
    marks.settle(second, Err("second".into()));
    assert_eq!(marks.mark(RowId(1), &col("a"), 0), Some(Mark::Failed("second")));
    assert_eq!(put_back(&mut marks), Some(set(1, 0)));
    // Answered the other way round.
    let (first, second) = (send(&mut marks, 0, 1), send(&mut marks, 1, 2));
    marks.settle(second, Err("second".into()));
    marks.settle(first, Err("first".into()));
    assert_eq!(marks.mark(RowId(1), &col("a"), 0), Some(Mark::Failed("second")));
    assert_eq!(put_back(&mut marks), Some(set(1, 0)));
    // A later batch refused while the earlier one is saved puts back 1.
    let (first, second) = (send(&mut marks, 0, 1), send(&mut marks, 1, 2));
    marks.settle(second, Err("second".into()));
    marks.settle(first, Ok(()));
    assert_eq!(put_back(&mut marks), Some(set(1, 1)));
    assert!(marks.is_empty());
}

#[test]
fn sending_a_failed_cell_again_keeps_the_value_the_store_holds() {
    let mut marks = CellMarks::default();
    let first = send(&mut marks, 0, 1);
    marks.settle(first, Err("no".into()));
    let again = send(&mut marks, 1, 2);
    marks.settle(again, Err("still no".into()));
    assert_eq!(put_back(&mut marks), Some(set(1, 0)));
}

#[test]
fn a_value_from_elsewhere_outlasts_the_answers_to_earlier_batches() {
    let mut marks = CellMarks::default();
    let (first, second) = (send(&mut marks, 0, 1), send(&mut marks, 1, 2));
    marks.replaced(&[cell(1, "a", 50)]);
    assert!(marks.is_empty());
    marks.settle(first, Ok(()));
    marks.settle(second, Err("no".into()));
    assert_eq!(marks.mark(RowId(1), &col("a"), 0), None);
    assert_eq!(put_back(&mut marks), None);
    // Sent again from 50 and refused: 50 goes back.
    let again = send(&mut marks, 50, 7);
    marks.settle(again, Err("no".into()));
    assert_eq!(put_back(&mut marks), Some(set(1, 50)));
}
