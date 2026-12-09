// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Queries of a big table worked out in the background: the same rows
//! as at once, the old rows shown meanwhile, newer work cancelling
//! older, and edits made meanwhile kept.

extern crate ui as gpui;

use std::cell::RefCell;
use std::rc::Rc;

use grid_core::*;
use grid_gpui::{Computing, GridEvent, GridState, PivotTable};
use grid_query::ViewResult;
use ui::{AppContext as _, Entity, TestAppContext};

const ROWS: usize = 3_000;

fn col(id: &str) -> ColumnId {
    ColumnId::new(id)
}

/// A seeded table with nulls, not-a-number, repeated text and a tree.
fn table() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("team", "Team", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
        ColumnSpec::new("x", "X", ColumnType::Float),
        ColumnSpec::new("parent", "Parent", ColumnType::Ref),
    ]);
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for at in 0..ROWS {
        let n = next();
        let name = match n % 11 {
            0 => Value::Null,
            1 => Value::text(""),
            _ => Value::text(&format!("Ünit {:04}", n % 997)),
        };
        let team = Value::text(["core", "apps", "infra", "Äpps"][(n >> 8) as usize % 4]);
        let int = if n % 13 == 0 { Value::Null } else { Value::Int((n >> 16) as i64 % 200 - 100) };
        let x = match (n >> 24) % 17 {
            0 => Value::Null,
            1 => Value::Float(f64::NAN),
            2 => Value::Float(-0.0),
            _ => Value::Float(((n >> 32) % 10_000) as f64 / 7.0 - 700.0),
        };
        // Each row's parent is an earlier row, or none.
        let parent = match at {
            0 => Value::Null,
            _ if n % 3 == 0 => Value::Null,
            _ => Value::Ref(1 + (n >> 40) % at as u64),
        };
        table.push(&[name, team, int, x, parent]).unwrap();
    }
    table
}

fn sort(id: &str, direction: Direction) -> SortKey {
    SortKey::new(id, direction)
}

fn queries() -> Vec<ViewQuery> {
    use Direction::{Ascending as Up, Descending as Down};
    let is = |id: &str, compare, value| Filter::Is { column: col(id), compare, value };
    let figures = vec![
        Aggregate::new("n", AggregateFn::Sum),
        Aggregate::new("x", AggregateFn::Average),
        Aggregate::new("x", AggregateFn::Max),
        Aggregate::new("name", AggregateFn::CountDistinct),
    ];
    vec![
        ViewQuery { sort: vec![sort("x", Up)], ..Default::default() },
        ViewQuery { sort: vec![sort("x", Down)], ..Default::default() },
        ViewQuery { sort: vec![sort("team", Up), sort("n", Down)], ..Default::default() },
        ViewQuery { sort: vec![sort("name", Down)], ..Default::default() },
        ViewQuery {
            filter: Some(is("n", Compare::Lt, Value::Int(0))),
            sort: vec![sort("x", Up)],
            ..Default::default()
        },
        ViewQuery { filter: Some(is("x", Compare::Gt, Value::Float(0.0))), ..Default::default() },
        ViewQuery { search: "unit 00".into(), sort: vec![sort("n", Up)], ..Default::default() },
        ViewQuery {
            group_by: vec![col("team")],
            aggregates: figures.clone(),
            sort: vec![sort("x", Down)],
            ..Default::default()
        },
        ViewQuery {
            group_by: vec![col("team"), col("n")],
            aggregates: figures,
            expanded: Expansion::Only(vec![vec![Value::text("apps")]]),
            ..Default::default()
        },
        ViewQuery {
            tree: Some(TreeSpec { parent: col("parent") }),
            sort: vec![sort("n", Up)],
            ..Default::default()
        },
        ViewQuery {
            tree: Some(TreeSpec { parent: col("parent") }),
            search: "unit 01".into(),
            ..Default::default()
        },
    ]
}

fn pivot_query() -> ViewQuery {
    let spec = PivotSpec {
        rows: vec![PivotField::new("team")],
        columns: vec![PivotField::new("n")],
        values: vec![
            Aggregate::new("x", AggregateFn::Sum),
            Aggregate::new("x", AggregateFn::Average),
        ],
        totals: PivotTotals::default(),
        row_order: None,
    };
    let filter = Filter::Is { column: col("n"), compare: Compare::Lt, value: Value::Int(-90) };
    ViewQuery { pivot: Some(spec), filter: Some(filter), ..ViewQuery::default() }
}

/// A grid over the table, worked out in the background from `rows`.
fn grid(cx: &mut TestAppContext, rows: Option<usize>) -> Entity<GridState> {
    let state = cx.new(|cx| GridState::new(table(), cx));
    state.update(cx, |state, cx| state.set_background_rows(rows, cx));
    cx.run_until_parked();
    state
}

fn events(cx: &mut TestAppContext, state: &Entity<GridState>) -> Rc<RefCell<Vec<Computing>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let into = seen.clone();
    cx.update(|cx| {
        cx.subscribe(state, move |_, event: &GridEvent, _| {
            if let GridEvent::Computing(computing) = event {
                into.borrow_mut().push(*computing);
            }
        })
        .detach();
    });
    seen
}

/// The result, every float written exactly (not-a-number included).
fn rows(cx: &mut TestAppContext, state: &Entity<GridState>) -> String {
    format!("{:?}", state.update(cx, |state, _| state.result()))
}

fn result(cx: &mut TestAppContext, state: &Entity<GridState>) -> Rc<ViewResult> {
    state.update(cx, |state, _| state.result())
}

fn set(cx: &mut TestAppContext, state: &Entity<GridState>, query: &ViewQuery) {
    state.update(cx, |state, cx| state.set_query(query.clone(), cx));
}

fn pivot(cx: &mut TestAppContext, state: &Entity<GridState>) -> Rc<RefCell<Option<String>>> {
    let laid = Rc::new(RefCell::new(None));
    let into = laid.clone();
    state.update(cx, |state, cx| {
        state.pivot_table_with(pivot_query(), cx, move |table, _| {
            *into.borrow_mut() =
                Some(table.map(|table| laid_out(&table)).unwrap_or_else(|why| why));
        });
    });
    laid
}

/// A pivot's figures, columns and cells, every float written exactly.
fn laid_out(pivot: &PivotTable) -> String {
    let table = &pivot.table;
    let cells: Vec<_> = (0..table.len()).map(|row| table.row(row)).collect();
    format!("{:?}\n{:?}\n{cells:?}", pivot.result, table.specs())
}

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
    // The rows shown are the old ones; the edited cell shows its new
    // value, and the deleted row no text.
    assert_eq!(rows(cx, &behind), before);
    let texts = behind.update(cx, |state, _| {
        let at = |state: &mut GridState, id| (0..ROWS).find(|row| state.row_id(*row) == Some(id));
        let (first, doomed) = (at(state, first).unwrap(), at(state, doomed).unwrap());
        (state.cell_text(first, 2), state.cell_text(doomed, 2))
    });
    assert_eq!(texts, ("-1000".to_owned(), String::new()));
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
fn a_row_added_meanwhile_is_made_active_once_it_shows(cx: &mut TestAppContext) {
    let behind = grid(cx, Some(1));
    let query = ViewQuery { sort: vec![sort("name", Direction::Ascending)], ..Default::default() };
    set(cx, &behind, &query);
    cx.run_until_parked();
    behind.update(cx, |state, cx| {
        state.click(grid_interact::Cell { row: 3, column: 1 }, false, false, cx)
    });
    // The new row's empty name sorts last, far from the active row; it
    // is added while the rows are worked out again.
    let added = behind.update(cx, |state, cx| state.insert_row(true, cx)).expect("added");
    assert!(behind.read_with(cx, |state, _| state.is_computing()));
    cx.run_until_parked();
    let active = behind.read_with(cx, |state, _| state.selection().active);
    assert_eq!(behind.update(cx, |state, _| state.row_id(active.row)), Some(added));
    assert_eq!(active.column, 1);
}
