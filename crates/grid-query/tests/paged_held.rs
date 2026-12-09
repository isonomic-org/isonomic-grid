// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Refused cells held on screen over rows that live elsewhere, until
//! put back, typed again or given a value by the source; and rows
//! deleted and moved put back where they were by the inverse edits.

mod paged_common;

use grid_core::*;
use grid_query::*;
use paged_common::*;

fn loaded(rows: usize) -> (Source, PagedRows) {
    let (source, mut paged) = open(rows, config(100));
    paged.hold_refused(true);
    show(&source, &mut paged, 0..30);
    (source, paged)
}

fn stored(source: &Source, row: usize) -> Value {
    source.with(|source| source.table().get(row, 1))
}

fn names(paged: &PagedRows, rows: std::ops::Range<usize>) -> Vec<String> {
    let name = |row| paged.value(row, 0).and_then(Value::as_str).unwrap_or_default().to_owned();
    rows.map(name).collect()
}

fn n_column() -> ColumnId {
    ColumnId::new("n")
}

#[test]
fn a_refused_cell_is_held_until_put_back() {
    let (source, mut paged) = loaded(300);
    let row = paged.row_id(3).unwrap();
    source.fail_edits(Some("no"));
    paged.send(&[set_n(row, 77)]).unwrap();
    settle(&source, &mut paged);
    assert_eq!((n(&paged, 3), stored(&source, 3)), (Some(77), Value::Int(3)));
    assert!(paged.is_held(row, &n_column()));
    // Fetched again, it still shows what was refused.
    paged.reload();
    show(&source, &mut paged, 0..30);
    assert_eq!(n(&paged, 3), Some(77));
    let version = paged.version();
    assert!(paged.release(row, &n_column()));
    assert!(paged.version() > version);
    assert_eq!(n(&paged, 3), Some(3));
    assert!(!paged.is_held(row, &n_column()) && !paged.release(row, &n_column()));
    // Unknown rows and columns are not held.
    assert!(!paged.release(RowId(9_999), &n_column()));
    assert!(!paged.is_held(row, &ColumnId::new("nothing")));
}

#[test]
fn typed_again_a_held_cell_goes_from_what_the_source_holds() {
    let (source, mut paged) = loaded(300);
    let row = paged.row_id(3).unwrap();
    source.fail_edits(Some("no"));
    paged.send(&[set_n(row, 77)]).unwrap();
    settle(&source, &mut paged);
    let (_, shown) = paged.send(&[set_n(row, 78)]).unwrap();
    let change = Change::Cell { row, column: n_column(), old: Value::Int(3), new: Value::Int(78) };
    assert_eq!(shown, vec![change]);
    assert!(!paged.is_held(row, &n_column()));
    settle(&source, &mut paged);
    // Refused again, it is held again over the same value.
    assert!(paged.release(row, &n_column()));
    assert_eq!(n(&paged, 3), Some(3));
}

#[test]
fn the_source_s_value_replaces_a_held_cell() {
    let (source, mut paged) = loaded(300);
    let row = paged.row_id(3).unwrap();
    source.fail_edits(Some("no"));
    paged.send(&[set_n(row, 77)]).unwrap();
    settle(&source, &mut paged);
    source.with(|table| table.apply(&[set_n(row, -3)]).unwrap());
    paged.poll(source.now());
    assert_eq!(n(&paged, 3), Some(-3));
    assert!(!paged.is_held(row, &n_column()));
    // A row deleted takes its held cells with it.
    let other = paged.row_id(4).unwrap();
    paged.send(&[set_n(other, 44)]).unwrap();
    settle(&source, &mut paged);
    assert!(paged.is_held(other, &n_column()));
    source.with(|table| table.apply(&[Edit::DeleteRow { row: other }]).unwrap());
    paged.poll(source.now());
    assert!(!paged.is_held(other, &n_column()));
}

#[test]
fn two_refused_batches_over_one_cell_hold_what_the_source_has() {
    // Answered in order.
    let (source, mut paged) = loaded(300);
    let row = paged.row_id(0).unwrap();
    source.fail_edits(Some("no"));
    paged.send(&[set_n(row, 1)]).unwrap();
    paged.send(&[set_n(row, 2)]).unwrap();
    settle(&source, &mut paged);
    assert_eq!(n(&paged, 0), Some(2));
    assert!(paged.release(row, &n_column()));
    assert_eq!(n(&paged, 0), Some(0));

    // The later one answered first.
    let (source, mut paged) = loaded(300);
    let row = paged.row_id(0).unwrap();
    source.fail_edits(Some("no"));
    source.set_latency(LATENCY * 4);
    paged.send(&[set_n(row, 1)]).unwrap();
    source.set_latency(LATENCY);
    paged.send(&[set_n(row, 2)]).unwrap();
    source.advance(LATENCY);
    paged.poll(source.now());
    assert_eq!(n(&paged, 0), Some(2));
    settle(&source, &mut paged);
    assert_eq!(n(&paged, 0), Some(2));
    assert!(paged.release(row, &n_column()));
    assert_eq!((n(&paged, 0), stored(&source, 0)), (Some(0), Value::Int(0)));
}

#[test]
fn not_holding_puts_refused_cells_back() {
    let (source, mut paged) = loaded(300);
    let row = paged.row_id(3).unwrap();
    source.fail_edits(Some("no"));
    paged.send(&[set_n(row, 77)]).unwrap();
    settle(&source, &mut paged);
    paged.hold_refused(false);
    assert_eq!(n(&paged, 3), Some(3));
    assert!(!paged.is_held(row, &n_column()));
    // And later refusals go back at once.
    paged.send(&[set_n(row, 78)]).unwrap();
    settle(&source, &mut paged);
    assert_eq!(n(&paged, 3), Some(3));
}

#[test]
fn rows_deleted_and_moved_go_back_where_they_were() {
    let (source, mut paged) = loaded(300);
    let (two, three) = (paged.row_id(2).unwrap(), paged.row_id(3).unwrap());
    paged.send(&[Edit::DeleteRow { row: two }, Edit::DeleteRow { row: three }]).unwrap();
    let answers: Vec<Settled> =
        settle(&source, &mut paged).into_iter().flat_map(|polled| polled.settled).collect();
    let deleted = answers[0].outcome.clone().unwrap();
    assert_eq!(names(&paged, 0..3), ["row 00000", "row 00001", "row 00004"]);
    let (_, shown) = paged.send(&Change::undo_all(&deleted)).unwrap();
    assert!(shown.is_empty(), "rows show when the source confirms");
    settle(&source, &mut paged);
    assert_eq!(paged.position_of(two), Some(2));
    assert_eq!(
        names(&paged, 0..5),
        ["row 00000", "row 00001", "row 00002", "row 00003", "row 00004"]
    );

    let moved = Edit::MoveRow { row: two, before: paged.row_id(10) };
    paged.send(&[moved]).unwrap();
    let answers: Vec<Settled> =
        settle(&source, &mut paged).into_iter().flat_map(|polled| polled.settled).collect();
    assert_eq!(paged.position_of(two), Some(9));
    paged.send(&Change::undo_all(answers[0].outcome.as_ref().unwrap())).unwrap();
    settle(&source, &mut paged);
    assert_eq!(paged.position_of(two), Some(2));
    assert_eq!(paged.row_count(), 300);
}

#[test]
fn a_cell_of_a_row_not_loaded_shows_its_edit_when_the_row_loads_first() {
    let (source, mut paged) = loaded(10_000);
    let far = RowId(5_001);
    let known =
        |row: RowId, column: usize| (row == far && column == 1).then_some(Value::Int(5_000));
    // The source is slow to answer the edit.
    source.set_latency(LATENCY * 10);
    let (_, shown) = paged.send_known(&[set_n(far, 9)], &known).unwrap();
    source.set_latency(LATENCY);
    // The answer lists the cell, with the old value it was given.
    let old = Value::Int(5_000);
    assert_eq!(shown, vec![Change::Cell { row: far, column: n_column(), old, new: Value::Int(9) }]);
    // The row loads before the source answers the edit: it shows it.
    paged.show(4_990..5_010, source.now());
    let at = (0..200).find_map(|_| {
        source.advance(LATENCY);
        paged.poll(source.now());
        paged.position_of(far)
    });
    let at = at.expect("the row loads");
    assert_eq!(n(&paged, at), Some(9));
    assert_eq!(paged.unsettled(), 1);
    settle(&source, &mut paged);
    assert_eq!(stored(&source, 5_000), Value::Int(9));
}

#[test]
fn big_refused_batches_of_rows_not_loaded_are_settled_cell_by_cell_quickly() {
    let (source, mut paged) = loaded(30_000);
    source.fail_edits(Some("no"));
    let rows: Vec<RowId> = (10_000..30_000).map(|at| RowId(at + 1)).collect();
    let known = |_: RowId, column: usize| (column == 1).then_some(Value::Int(0));
    for value in [1, 2] {
        let edits: Vec<Edit> = rows.iter().map(|row| set_n(*row, value)).collect();
        paged.send_known(&edits, &known).unwrap();
    }
    settle(&source, &mut paged);
    // Both refused and held: the cells hold what was refused last.
    assert!(paged.is_held(rows[0], &n_column()));
    assert_eq!(paged.unsettled(), 0);
}
