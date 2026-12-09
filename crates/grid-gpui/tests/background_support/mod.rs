// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A seeded table and grids over it, worked out at once or in the
//! background, for the tests of background work.
#![allow(dead_code)]

use std::cell::RefCell;
use std::rc::Rc;

use grid_core::*;
use grid_gpui::{Computing, GridEvent, GridState, PivotTable};
use grid_query::ViewResult;
use ui::{AppContext as _, Entity, TestAppContext};

pub const ROWS: usize = 3_000;

pub fn col(id: &str) -> ColumnId {
    ColumnId::new(id)
}

/// A seeded table with nulls, not-a-number, repeated text and a tree.
pub fn table() -> Table {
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

pub fn sort(id: &str, direction: Direction) -> SortKey {
    SortKey::new(id, direction)
}

pub fn queries() -> Vec<ViewQuery> {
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

pub fn pivot_query() -> ViewQuery {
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
pub fn grid(cx: &mut TestAppContext, rows: Option<usize>) -> Entity<GridState> {
    let state = cx.new(|cx| GridState::new(table(), cx));
    state.update(cx, |state, cx| state.set_background_rows(rows, cx));
    cx.run_until_parked();
    state
}

pub fn events(cx: &mut TestAppContext, state: &Entity<GridState>) -> Rc<RefCell<Vec<Computing>>> {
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
pub fn rows(cx: &mut TestAppContext, state: &Entity<GridState>) -> String {
    format!("{:?}", state.update(cx, |state, _| state.result()))
}

pub fn result(cx: &mut TestAppContext, state: &Entity<GridState>) -> Rc<ViewResult> {
    state.update(cx, |state, _| state.result())
}

pub fn set(cx: &mut TestAppContext, state: &Entity<GridState>, query: &ViewQuery) {
    state.update(cx, |state, cx| state.set_query(query.clone(), cx));
}

pub fn pivot(cx: &mut TestAppContext, state: &Entity<GridState>) -> Rc<RefCell<Option<String>>> {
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
pub fn laid_out(pivot: &PivotTable) -> String {
    let table = &pivot.table;
    let cells: Vec<_> = (0..table.len()).map(|row| table.row(row)).collect();
    format!("{:?}\n{:?}\n{cells:?}", pivot.result, table.specs())
}
