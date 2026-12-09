// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Edits against rows that live elsewhere: shown at once, taken by
//! the source all or nothing, put back when refused; changes other
//! parties make; and pages a source should not send.

mod paged_common;

use grid_core::*;
use grid_query::*;
use paged_common::*;

fn loaded(rows: usize) -> (Source, PagedRows) {
    let (source, mut paged) = open(rows, config(100));
    show(&source, &mut paged, 0..30);
    (source, paged)
}

fn stored(source: &Source, row: usize) -> Value {
    source.with(|source| source.table().get(row, 1))
}

fn settled(polls: Vec<Polled>) -> Vec<Settled> {
    polls.into_iter().flat_map(|polled| polled.settled).collect()
}

#[test]
fn a_cell_edit_shows_at_once_and_the_source_takes_it_later() {
    let (source, mut paged) = loaded(300);
    let row = paged.row_id(3).unwrap();
    let (id, shown) = paged.send(&[set_n(row, 77)]).unwrap();
    let change =
        Change::Cell { row, column: ColumnId::new("n"), old: Value::Int(3), new: Value::Int(77) };
    assert_eq!(shown, vec![change.clone()]);
    // On screen before the source has it.
    assert_eq!((n(&paged, 3), stored(&source, 3)), (Some(77), Value::Int(3)));
    assert_eq!(paged.unsettled(), 1);
    let answers = settled(settle(&source, &mut paged));
    assert_eq!(answers.len(), 1);
    let Settled { id: answered, shown: back, outcome, .. } = &answers[0];
    assert_eq!((*answered, back, outcome), (id, &shown, &Ok(vec![change])));
    assert_eq!(
        (n(&paged, 3), stored(&source, 3), paged.unsettled()),
        (Some(77), Value::Int(77), 0)
    );
}

#[test]
fn a_refused_batch_changes_nothing_anywhere() {
    let (source, mut paged) = loaded(300);
    let (first, second) = (paged.row_id(1).unwrap(), paged.row_id(2).unwrap());
    // The last edit names a row the source does not have.
    let batch = [set_n(first, 10), set_n(second, 20), Edit::DeleteRow { row: RowId(9_999) }];
    paged.send(&batch).unwrap();
    assert_eq!((n(&paged, 1), n(&paged, 2)), (Some(10), Some(20)));
    let answers = settled(settle(&source, &mut paged));
    assert_eq!(answers[0].outcome, Err(SourceError::UnknownRow(RowId(9_999))));
    assert_eq!((n(&paged, 1), n(&paged, 2)), (Some(1), Some(2)));
    assert_eq!((stored(&source, 1), stored(&source, 2)), (Value::Int(1), Value::Int(2)));
    assert_eq!(source.with(|source| source.table().len()), 300);
}

#[test]
fn an_edit_that_cannot_be_shown_is_refused_before_it_is_sent() {
    let (source, mut paged) = loaded(1_000);
    let row = paged.row_id(0).unwrap();
    let far = source.with(|source| source.table().row_id(900)).unwrap();
    let text = Edit::SetCell { row, column: ColumnId::new("n"), value: Value::text("x") };
    let nowhere = Edit::SetCell { row, column: ColumnId::new("zz"), value: Value::Null };
    for (batch, error) in [
        (vec![set_n(row, 5), set_n(far, 5)], SourceError::UnknownRow(far)),
        (vec![set_n(row, 5), text], SourceError::WrongType(ColumnId::new("n"))),
        (vec![set_n(row, 5), nowhere], SourceError::UnknownColumn),
        (vec![Edit::insert(vec![Value::Int(1)])], SourceError::WrongType(ColumnId::new("name"))),
    ] {
        assert_eq!(paged.send(&batch).unwrap_err(), error);
    }
    // Nothing was shown, nothing was sent.
    assert_eq!((n(&paged, 0), paged.unsettled(), source.waiting()), (Some(0), 0, 0));
}

#[test]
fn rows_added_and_deleted_show_when_the_source_confirms() {
    let (source, mut paged) = loaded(150);
    let first = paged.row_id(0).unwrap();
    let new =
        Edit::InsertRow { values: vec![Value::text("new"), Value::Int(-1)], before: Some(first) };
    paged.send(&[new]).unwrap();
    // Not on screen yet: where it goes is the source's to say.
    assert_eq!((paged.row_count(), n(&paged, 0)), (150, Some(0)));
    settle(&source, &mut paged);
    assert_eq!((paged.count(), n(&paged, 0), n(&paged, 1)), (Count::Exact(151), Some(-1), Some(0)));
    // The row keeps the ID the source gave it.
    let inserted = paged.row_id(0).unwrap();
    assert_eq!(Some(inserted), source.with(|source| source.table().row_id(0)));
    paged.send(&[Edit::DeleteRow { row: inserted }, Edit::DeleteRow { row: first }]).unwrap();
    settle(&source, &mut paged);
    assert_eq!((paged.count(), n(&paged, 0)), (Count::Exact(149), Some(1)));
    assert_eq!(paged.position_of(first), None);
}

#[test]
fn undo_is_the_inverse_sent_through_the_same_source() {
    let (source, mut paged) = loaded(300);
    let row = paged.row_id(4).unwrap();
    let (_, shown) = paged.send(&[set_n(row, 400)]).unwrap();
    settle(&source, &mut paged);
    paged.send(&Change::undo_all(&shown)).unwrap();
    assert_eq!(n(&paged, 4), Some(4));
    settle(&source, &mut paged);
    assert_eq!(stored(&source, 4), Value::Int(4));
    // It can fail like any edit, and then the value stays.
    let (_, shown) = paged.send(&[set_n(row, 500)]).unwrap();
    settle(&source, &mut paged);
    source.fail_edits(Some("read-only now"));
    paged.send(&Change::undo_all(&shown)).unwrap();
    let answers = settled(settle(&source, &mut paged));
    assert_eq!(answers[0].outcome, Err(SourceError::Failed("read-only now".into())));
    assert_eq!((n(&paged, 4), stored(&source, 4)), (Some(500), Value::Int(500)));
}

#[test]
fn two_batches_over_one_cell_settle_in_any_order() {
    // The first is refused and the second kept.
    let (source, mut paged) = loaded(300);
    let row = paged.row_id(0).unwrap();
    source.fail_edits(Some("no"));
    paged.send(&[set_n(row, 1)]).unwrap();
    source.advance(LATENCY - 1);
    paged.poll(source.now());
    paged.send(&[set_n(row, 2)]).unwrap();
    source.advance(1);
    assert_eq!(paged.poll(source.now()).settled.len(), 1);
    assert_eq!(n(&paged, 0), Some(2));
    source.fail_edits(None);
    settle(&source, &mut paged);
    assert_eq!((n(&paged, 0), stored(&source, 0)), (Some(2), Value::Int(2)));

    // Both refused: the cell is back at what it held before either.
    let (source, mut paged) = loaded(300);
    let row = paged.row_id(0).unwrap();
    source.fail_edits(Some("no"));
    paged.send(&[set_n(row, 1)]).unwrap();
    paged.send(&[set_n(row, 2)]).unwrap();
    settle(&source, &mut paged);
    assert_eq!((n(&paged, 0), stored(&source, 0)), (Some(0), Value::Int(0)));
}

#[test]
fn an_edit_under_a_sort_moves_its_row_once_the_source_answers() {
    let (source, mut paged) = open(300, config(100));
    let sort = vec![SortKey { column: ColumnId::new("n"), direction: Direction::Ascending }];
    paged.set_query(ViewQuery { sort, ..Default::default() }).unwrap();
    show(&source, &mut paged, 0..30);
    let row = paged.row_id(0).unwrap();
    paged.send(&[set_n(row, 1_000)]).unwrap();
    // Until the answer the row stays where it was, with its value.
    assert_eq!((paged.row_id(0), n(&paged, 0)), (Some(row), Some(1_000)));
    settle(&source, &mut paged);
    assert_eq!(n(&paged, 0), Some(1));
    show(&source, &mut paged, 270..300);
    assert_eq!((paged.row_id(299), n(&paged, 299)), (Some(row), Some(1_000)));
}

#[test]
fn changes_from_elsewhere_arrive_with_the_next_poll() {
    let (source, mut paged) = loaded(300);
    let row = paged.row_id(2).unwrap();
    source.with(|source| source.apply(&[set_n(row, 22)]).unwrap());
    let polled = paged.poll(source.now());
    assert!(matches!(polled.changes[..], [Change::Cell { row: at, .. }] if at == row));
    assert_eq!(n(&paged, 2), Some(22));
    // A cell with an edit waiting keeps it: the answer decides.
    paged.send(&[set_n(row, 33)]).unwrap();
    source.with(|source| source.apply(&[set_n(row, 44)]).unwrap());
    paged.poll(source.now());
    assert_eq!(n(&paged, 2), Some(33));
    settle(&source, &mut paged);
    assert_eq!((n(&paged, 2), stored(&source, 2)), (Some(33), Value::Int(33)));
    // A row deleted elsewhere: the rows shown stay until fetched again.
    source.with(|source| source.apply(&[Edit::DeleteRow { row }]).unwrap());
    paged.poll(source.now());
    assert_eq!(paged.row_id(2), Some(row));
    settle(&source, &mut paged);
    assert_eq!((paged.count(), n(&paged, 2)), (Count::Exact(299), Some(3)));
}

#[test]
fn an_edit_waiting_shows_over_rows_fetched_again() {
    let (source, mut paged) = loaded(300);
    let row = paged.row_id(5).unwrap();
    source.set_latency(LATENCY * 4);
    paged.send(&[set_n(row, 55)]).unwrap();
    source.set_latency(LATENCY);
    // Someone else's row change makes the grid fetch the rows again
    // before the edit is answered.
    source.with(|source| source.apply(&[Edit::insert(Vec::new())]).unwrap());
    paged.poll(source.now());
    source.advance(LATENCY);
    assert!(paged.poll(source.now()).loaded);
    assert_eq!((n(&paged, 5), paged.unsettled()), (Some(55), 1));
    settle(&source, &mut paged);
    assert_eq!((n(&paged, 5), stored(&source, 5)), (Some(55), Value::Int(55)));
}

/// A source that answers every fetch at once with whatever a test
/// tells it to.
struct Odd {
    schema: Vec<ColumnSpec>,
    page: fn(std::ops::Range<usize>) -> Result<Page, SourceError>,
    answers: Vec<(RequestId, SourceReply)>,
    fetches: usize,
}

impl PagedSource for Odd {
    fn schema(&self) -> &[ColumnSpec] {
        &self.schema
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }
    fn start(&mut self, id: RequestId, request: SourceRequest) {
        if let SourceRequest::Fetch(fetch) = request
            && let PageRequest::Range(range) = fetch.page
        {
            self.fetches += 1;
            self.answers.push((id, SourceReply::Page((self.page)(range))));
        }
    }
    fn poll(&mut self) -> Vec<(RequestId, SourceReply)> {
        std::mem::take(&mut self.answers)
    }
}

fn odd(page: fn(std::ops::Range<usize>) -> Result<Page, SourceError>) -> PagedRows {
    let schema = table(0).specs().to_vec();
    let source = Odd { schema, page, answers: Vec::new(), fetches: 0 };
    PagedRows::new(Box::new(source), config(10))
}

fn data(range: std::ops::Range<usize>) -> Vec<PageRow> {
    range
        .map(|at| PageRow::Data {
            id: RowId(at as u64 + 1),
            values: vec![Value::Null, Value::Int(at as i64)],
        })
        .collect()
}

fn drive(paged: &mut PagedRows, rows: std::ops::Range<usize>) -> Vec<SourceError> {
    let mut errors = Vec::new();
    for now in 0..20 {
        paged.show(rows.clone(), now);
        errors.extend(paged.poll(now).errors);
    }
    errors
}

#[test]
fn pages_a_source_should_not_send_are_cut_to_fit() {
    // More rows than asked, and rows with too few and too many values.
    let mut paged = odd(|range| {
        let mut rows = data(range.start..range.end + 5);
        rows[0] = PageRow::Data { id: RowId(range.start as u64 + 1), values: Vec::new() };
        rows[1] = PageRow::Data { id: RowId(range.start as u64 + 2), values: vec![Value::Null; 9] };
        Ok(Page::new(rows, Count::Exact(25)))
    });
    assert!(drive(&mut paged, 0..25).is_empty());
    assert_eq!((paged.row_count(), paged.cached_rows()), (25, 25));
    assert_eq!(paged.row(0).unwrap().values, vec![Value::Null, Value::Null]);
    assert_eq!(paged.row(1).unwrap().values.len(), 2);
    assert_eq!((n(&paged, 12), n(&paged, 24)), (Some(12), Some(24)));
    assert!(paged.row(25).is_none());

    // Group rows where flat rows were asked for.
    let mut paged = odd(|_| {
        let group = PageRow::Group { key: Value::Null, count: 3, aggregates: Vec::new() };
        Ok(Page::new(vec![group], Count::Exact(3)))
    });
    let errors = drive(&mut paged, 0..3);
    assert!(matches!(errors[..], [SourceError::Unsupported(_)]));
    assert_eq!(paged.cached_rows(), 0);

    // A count with no rows behind it is asked about once, not on
    // every frame.
    let mut paged = odd(|_| Ok(Page::new(Vec::new(), Count::Exact(1_000_000))));
    assert!(drive(&mut paged, 0..30).is_empty());
    assert_eq!((paged.row_count(), paged.cached_rows()), (1_000_000, 0));

    // A count that shrinks takes the rows past it away.
    let mut paged = odd(|range| {
        let count = if range.start == 0 { 40 } else { 12 };
        let end = range.end.min(count);
        Ok(Page::new(data(range.start.min(end)..end), Count::Exact(count)))
    });
    drive(&mut paged, 0..30);
    assert_eq!((paged.row_count(), paged.cached_rows()), (12, 12));
}

#[test]
fn a_page_shorter_than_asked_is_topped_up_when_the_count_is_exact() {
    // Three rows a page, as a source that sizes pages by bytes does.
    let mut paged = odd(|range| {
        let end = range.end.min(range.start + 3).min(25);
        Ok(Page::new(data(range.start.min(end)..end), Count::Exact(25)))
    });
    drive(&mut paged, 0..10);
    assert!((0..20).all(|row| n(&paged, row) == Some(row as i64)));
    assert_eq!(paged.row_count(), 25);
}

#[test]
fn a_cell_changed_elsewhere_while_an_edit_waits_ends_as_the_source_has_it() {
    // The edit is refused: the cell goes to the other party's value,
    // not to what it held before.
    let (source, mut paged) = loaded(300);
    let row = paged.row_id(0).unwrap();
    source.fail_edits(Some("no"));
    paged.send(&[set_n(row, 2)]).unwrap();
    source.with(|source| source.apply(&[set_n(row, 9)]).unwrap());
    paged.poll(source.now());
    assert_eq!(n(&paged, 0), Some(2));
    settle(&source, &mut paged);
    assert_eq!((n(&paged, 0), stored(&source, 0)), (Some(9), Value::Int(9)));
}

#[test]
fn a_cell_of_a_row_not_loaded_is_sent_when_what_it_holds_is_known() {
    let (source, mut paged) = loaded(10_000);
    let far = RowId(5_001);
    assert!(paged.position_of(far).is_none());
    // Not known: refused before anything is sent.
    assert_eq!(paged.send(&[set_n(far, 9)]), Err(SourceError::UnknownRow(far)));
    // Known, as rows fetched apart from the cache are: sent, and the
    // change names the old value.
    let known =
        |row: RowId, column: usize| (row == far && column == 1).then_some(Value::Int(5_000));
    let (_, shown) = paged.send_known(&[set_n(far, 9)], &known).unwrap();
    let change = Change::Cell {
        row: far,
        column: ColumnId::new("n"),
        old: Value::Int(5_000),
        new: Value::Int(9),
    };
    assert_eq!(shown, vec![change]);
    settle(&source, &mut paged);
    assert_eq!(stored(&source, 5_000), Value::Int(9));
}
