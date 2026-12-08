// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The grid used end to end, as an app would: a file imported, then
//! sorted, filtered, searched, grouped, selected, edited, undone,
//! copied, pasted and exported, in a headless window. Then the same
//! calls at scale and in rapid sequences. Cases that fail today are
//! ignored with the finding they belong to.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{open_table, settle};
use grid_core::{
    ColumnId, ColumnSpec, ColumnType, Condition, Direction, Limits, SortKey, Table, Value,
    ViewQuery,
};
use grid_formats::{ExportOptions, import_delimited};
use grid_gpui::{GridEvent, GridState, GridView};
use grid_interact::Cell;
use ui::{Entity, TestAppContext, VisualTestContext};

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    settle(cx);
    out
}

fn col(name: &str) -> ColumnId {
    ColumnId::new(name)
}

fn events(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Rc<RefCell<Vec<GridEvent>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let sink = seen.clone();
    let state = view.read_with(cx, |view, _| view.state().clone());
    cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &GridEvent, _| sink.borrow_mut().push(event.clone()))
            .detach()
    });
    seen
}

/// Plain text of every cell shown, group rows as their first cell.
fn shown(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<Vec<String>> {
    with(view, cx, |state, _| {
        let (rows, columns) = (state.row_count(), state.column_count());
        (0..rows).map(|row| (0..columns).map(|c| state.plain_text(row, c)).collect()).collect()
    })
}

const FILE: &str = "\
name,team,points,joined
Ana,core,12,2021-03-04
Bo,apps,7,2020-11-30
Cy,core,,2022-01-15
Dee,infra,30,2019-06-01
Éva,apps,7,2023-02-28
";

#[ui::test]
fn an_imported_file_is_worked_end_to_end(cx: &mut TestAppContext) {
    let table = import_delimited(FILE, ',', Limits::default()).unwrap();
    let types: Vec<ColumnType> = table.specs().iter().map(|spec| spec.ty).collect();
    assert_eq!(types, [ColumnType::Text, ColumnType::Text, ColumnType::Int, ColumnType::Date]);
    let (view, cx) = open_table(cx, table);
    let seen = events(&view, cx);

    // Sort by points, descending after a second click: the empty cell stays last.
    with(&view, cx, |state, cx| state.sort_by(2, cx));
    with(&view, cx, |state, cx| state.sort_by(2, cx));
    let names: Vec<String> = shown(&view, cx).into_iter().map(|row| row[0].clone()).collect();
    assert_eq!(names, ["Dee", "Ana", "Bo", "Éva", "Cy"], "ties by row ID, empty last");
    assert!(with(&view, cx, |state, _| state.header_text(2)).starts_with("points"));

    // Select Bo's points and edit it while sorted: the selection follows Bo.
    with(&view, cx, |state, cx| state.click(Cell { row: 2, column: 2 }, false, false, cx));
    let bo = with(&view, cx, |state, _| state.row_id(2)).unwrap();
    with(&view, cx, |state, cx| state.set_cell_text(2, 2, "40", cx)).unwrap();
    let active = with(&view, cx, |state, _| state.selection().active);
    assert_eq!(active, Cell { row: 0, column: 2 }, "Bo now sorts first");
    assert_eq!(with(&view, cx, |state, _| state.row_id(0)), Some(bo));

    // Undo and redo the edit.
    with(&view, cx, |state, cx| state.undo(cx));
    assert_eq!(with(&view, cx, |state, _| state.row_id(2)), Some(bo));
    with(&view, cx, |state, cx| state.redo(cx));
    assert_eq!(with(&view, cx, |state, _| state.row_id(0)), Some(bo));

    // A checklist on the team column and a search narrow the rows.
    let set = Condition::InSet(vec![Value::text("core"), Value::text("apps")]);
    assert!(with(&view, cx, |state, cx| state.set_column_filter(&col("c1"), Some(set), cx)));
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 4);
    with(&view, cx, |state, cx| state.set_search("EVA", cx));
    assert_eq!(shown(&view, cx), [["Éva", "apps", "7", "2023-02-28"]]);
    let status = with(&view, cx, |state, _| state.status());
    assert_eq!((status.rows.total, status.rows.matched), (5, 1));
    with(&view, cx, |state, cx| state.set_search("", cx));
    with(&view, cx, |state, cx| state.clear_filters(cx));
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 5);

    // Group by team: three groups, each closed and opened again.
    with(&view, cx, |state, cx| state.group_by(vec![col("c1")], cx));
    let rows = with(&view, cx, |state, _| state.row_count());
    assert_eq!(rows, 8);
    with(&view, cx, |state, cx| state.toggle_group(0, cx));
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 8 - 2);
    with(&view, cx, |state, cx| state.toggle_group(0, cx));
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 8);
    with(&view, cx, |state, cx| state.group_by(Vec::new(), cx));

    // Copy two rows, paste them under the last row as new rows, undo.
    with(&view, cx, |state, cx| state.sort(2, None, cx));
    with(&view, cx, |state, cx| state.click(Cell { row: 0, column: 0 }, false, false, cx));
    with(&view, cx, |state, cx| state.click(Cell { row: 1, column: 3 }, true, false, cx));
    let copied = with(&view, cx, |state, _| state.copy_text());
    assert_eq!(copied, "Ana\tcore\t12\t2021-03-04\nBo\tapps\t40\t2020-11-30\n");
    with(&view, cx, |state, cx| state.click(Cell { row: 4, column: 0 }, false, false, cx));
    with(&view, cx, |state, cx| state.paste_text(&copied, cx));
    let after = shown(&view, cx);
    assert_eq!(after.len(), 6, "one row pasted over Éva, one new");
    assert_eq!(after[4], ["Ana", "core", "12", "2021-03-04"]);
    assert_eq!(after[5], ["Bo", "apps", "40", "2020-11-30"]);
    with(&view, cx, |state, cx| state.undo(cx));
    assert_eq!(shown(&view, cx).len(), 5);
    assert_eq!(shown(&view, cx)[4][0], "Éva");

    // Insert and delete rows, each one step of undo.
    with(&view, cx, |state, cx| state.click(Cell { row: 1, column: 0 }, false, false, cx));
    let fresh = with(&view, cx, |state, cx| state.insert_row(true, cx)).unwrap();
    assert_eq!(with(&view, cx, |state, _| state.row_id(2)), Some(fresh));
    with(&view, cx, |state, cx| state.click(Cell { row: 0, column: 0 }, false, false, cx));
    with(&view, cx, |state, cx| state.click(Cell { row: 2, column: 0 }, true, false, cx));
    assert_eq!(with(&view, cx, |state, cx| state.delete_rows(cx)), 3);
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 3);
    with(&view, cx, |state, cx| state.undo(cx));
    with(&view, cx, |state, cx| state.undo(cx));
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 5);

    // Export the view as a file and read it back.
    let export = with(&view, cx, |state, _| state.export_text(ExportOptions::file()));
    assert_eq!(export.rows, 5);
    let back = import_delimited(&export.text, ',', Limits::default()).unwrap();
    let table = with(&view, cx, |state, _| state.table().clone());
    for row in 0..5 {
        assert_eq!(back.row(row), table.row(row));
    }
    assert!(!seen.borrow().iter().any(|event| matches!(event, GridEvent::Refused(_))));
}

fn big(rows: usize) -> Table {
    let specs = vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("team", "Team", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
        ColumnSpec::new("x", "X", ColumnType::Float),
    ];
    let mut table = Table::new(specs);
    for at in 0..rows {
        let x = if at % 101 == 0 { f64::NAN } else { (at % 977) as f64 / 4.0 };
        table
            .push(&[
                Value::text(&format!("row {at:06}")),
                Value::text(["core", "apps", "infra", "ops"][at % 4]),
                Value::Int((at * 7919 % 100_003) as i64),
                Value::Float(x),
            ])
            .unwrap();
    }
    table
}

#[ui::test]
fn rapid_sorts_filters_and_edits_on_a_large_grid_stay_consistent(cx: &mut TestAppContext) {
    let rows = 100_000;
    let (view, cx) = open_table(cx, big(rows));
    let seen = events(&view, cx);
    let mut seed = 0x1234_5678u64;
    let mut next = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    let mut edits = 0;
    for step in 0..120 {
        let r = next();
        match r % 6 {
            0 => with(&view, cx, |state, cx| state.sort_by((r >> 8) as usize % 4, cx)),
            1 => with(&view, cx, |state, cx| {
                let at = Value::Int((r >> 8) as i64 % 100_003);
                state.set_column_filter(&col("n"), Some(Condition::AtLeast(at)), cx);
            }),
            2 => with(&view, cx, |state, cx| {
                state.set_search(["", "core", "row 00", "zz"][(r >> 8) as usize % 4], cx)
            }),
            3 => with(&view, cx, |state, cx| {
                let groups = if r & 256 == 0 { vec![] } else { vec![col("team")] };
                state.group_by(groups, cx)
            }),
            4 => {
                let target = with(&view, cx, |state, _| {
                    let count = state.row_count().max(1);
                    let row = (r >> 8) as usize % count;
                    state.row_id(row).map(|id| (row, id))
                });
                if let Some((row, id)) = target {
                    let value = format!("{}", (r >> 20) % 1_000);
                    with(&view, cx, |state, cx| {
                        state.click(Cell { row, column: 2 }, false, false, cx);
                        state.set_cell_text(row, 2, &value, cx).unwrap();
                    });
                    edits += 1;
                    // The edited row is still the one selected, wherever it went.
                    let active = with(&view, cx, |state, _| state.selection().active);
                    let shown_id = with(&view, cx, |state, _| state.row_id(active.row));
                    let kept = with(&view, cx, |state, _| {
                        let table = state.table();
                        table.row_of(id).map(|at| table.get(at, 2))
                    });
                    assert_eq!(kept, Some(Value::Int(value.parse().unwrap())), "step {step}");
                    let in_view = with(&view, cx, |state, _| {
                        (0..state.row_count()).any(|row| state.row_id(row) == Some(id))
                    });
                    if in_view {
                        assert_eq!(
                            shown_id,
                            Some(id),
                            "step {step}: the selection follows its row"
                        );
                    }
                }
            }
            _ => with(&view, cx, |state, cx| state.undo(cx)),
        }
        let status = with(&view, cx, |state, _| state.status());
        assert_eq!(status.rows.total, rows, "step {step}");
        assert!(status.rows.matched <= rows);
    }
    assert!(edits > 0);
    assert!(!seen.borrow().iter().any(|event| matches!(event, GridEvent::Refused(_))));
}

#[ui::test]
fn a_large_selection_copies_deletes_and_undoes(cx: &mut TestAppContext) {
    let rows = 120_000;
    let (view, cx) = open_table(cx, big(rows));
    let seen = events(&view, cx);
    with(&view, cx, |state, cx| state.select_all(cx));
    let copied = with(&view, cx, |state, cx| state.copy(cx));
    assert_eq!((copied.rows, copied.truncated), (rows, false));
    // More rows than one step deletes is refused whole.
    assert_eq!(with(&view, cx, |state, cx| state.delete_rows(cx)), 0);
    assert!(seen.borrow().iter().any(|event| matches!(event, GridEvent::Refused(_))));
    // Paste the whole copy back over itself: one step, undone in one go.
    with(&view, cx, |state, cx| state.click(Cell::default(), false, false, cx));
    let before = with(&view, cx, |state, _| state.table().row(rows - 1));
    with(&view, cx, |state, cx| state.paste_text(&copied.text, cx));
    assert_eq!(with(&view, cx, |state, _| state.table().row(rows - 1)), before);
    assert_eq!(with(&view, cx, |state, _| state.row_count()), rows);
    with(&view, cx, |state, cx| state.undo(cx));
    assert_eq!(with(&view, cx, |state, _| state.row_count()), rows);
}

#[ui::test]
fn a_not_a_number_group_opens_again(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, big(300));
    with(&view, cx, |state, cx| state.group_by(vec![col("x")], cx));
    let rows = with(&view, cx, |state, _| state.row_count());
    // The not-a-number group comes after every number.
    let nan_group =
        (0..rows).rev().find(|row| with(&view, cx, |state, _| state.is_group(*row))).unwrap();
    with(&view, cx, |state, cx| state.toggle_group(nan_group, cx));
    let closed = with(&view, cx, |state, _| state.row_count());
    assert!(closed < rows);
    with(&view, cx, |state, cx| state.toggle_group(nan_group, cx));
    assert_eq!(with(&view, cx, |state, _| state.row_count()), rows, "the group opened again");
}

#[ui::test]
fn a_query_on_an_unknown_column_is_refused(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, big(10));
    let seen = events(&view, cx);
    let query = ViewQuery {
        sort: vec![SortKey { column: col("missing"), direction: Direction::Ascending }],
        ..ViewQuery::default()
    };
    with(&view, cx, |state, cx| state.set_query(query, cx));
    let refused = seen.borrow().iter().any(|event| matches!(event, GridEvent::Refused(_)));
    let rows = with(&view, cx, |state, _| state.row_count());
    assert!(refused || rows == 10, "the rows vanished without a word");
    assert!(refused, "the query was refused");
    assert_eq!(rows, 10, "the rows were kept");
    assert!(with(&view, cx, |state, _| state.query().sort.is_empty()), "the query was kept");
}

#[ui::test]
fn grouping_by_an_unknown_column_is_refused(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, big(10));
    let seen = events(&view, cx);
    with(&view, cx, |state, cx| state.group_by(vec![col("missing")], cx));
    assert!(seen.borrow().iter().any(|event| matches!(event, GridEvent::Refused(_))));
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 10);
    assert!(with(&view, cx, |state, _| state.query().group_by.is_empty()));
}
