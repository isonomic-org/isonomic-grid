// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Borders by style rules: the cells of rows that pass a filter take
//! borders, follow their rows through a sort, and change with edits.

extern crate ui as gpui;

mod common;

use common::{open, settle};
use grid_core::{ColumnId, Compare, Direction, Filter, SortKey, Value, ViewQuery};
use grid_gpui::{BorderRule, CellBorders, GridLines, GridView};
use ui::{Bounds, Entity, Pixels, TestAppContext, VisualTestContext};

fn lines(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<Bounds<Pixels>> {
    view.read_with(cx, |view, _| view.drawn_lines())
}

/// Rows whose N is at most 2 take a border on the left of their N.
fn small() -> BorderRule {
    let when =
        Filter::Is { column: ColumnId::new("n"), compare: Compare::Le, value: Value::Int(2) };
    BorderRule::new(when, CellBorders::new(false, false, true, false))
        .columns(vec![ColumnId::new("n")])
}

/// The view rows whose N cell has a border at its left edge.
fn bordered(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<usize> {
    let all = lines(view, cx);
    let count = view.update(cx, |view, cx| view.state().update(cx, |state, _| state.row_count()));
    (0..count)
        .filter(|row| {
            let Some(cell) = view.read_with(cx, |view, _| view.cell_bounds(*row, 2)) else {
                return false;
            };
            all.iter().any(|line| {
                line.origin.x == cell.origin.x
                    && line.origin.y == cell.origin.y
                    && line.size.height == cell.size.height
            })
        })
        .collect()
}

fn n(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize) -> String {
    view.update(cx, |view, cx| view.state().update(cx, |state, _| state.cell_text(row, 2)))
}

#[ui::test]
fn rows_that_pass_the_filter_are_bordered_and_follow_a_sort(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    view.update(cx, |view, cx| view.set_grid_lines(GridLines::new(false, false), cx));
    settle(cx);
    let before = lines(&view, cx).len();
    view.update(cx, |view, cx| view.set_border_rules(vec![small()], cx));
    settle(cx);
    assert_eq!(lines(&view, cx).len(), before + 2, "two cells bordered");
    // N counts down from 6, so the last two rows.
    assert_eq!(bordered(&view, cx), vec![4, 5]);
    assert_eq!(view.read_with(cx, |view, _| view.border_rules().len()), 1);

    // Sorted by N ascending, the same rows, now first.
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let sort = vec![SortKey::new("n", Direction::Ascending)];
            state.set_query(ViewQuery { sort, ..Default::default() }, cx);
        })
    });
    settle(cx);
    let rows = bordered(&view, cx);
    assert_eq!(rows, vec![0, 1]);
    for row in rows {
        let text = n(&view, cx, row);
        assert!(text == "1" || text == "2", "{text}");
    }

    // An edit that brings a row into the rule borders it too.
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.set_cell_text(5, 2, "0", cx)))
        .expect("edited");
    settle(cx);
    assert_eq!(bordered(&view, cx).len(), 3);

    // Taking the rules away takes the borders.
    view.update(cx, |view, cx| view.set_border_rules(Vec::new(), cx));
    settle(cx);
    assert_eq!(lines(&view, cx).len(), before);
}

#[ui::test]
fn rules_add_to_the_hosts_borders_and_a_bad_filter_borders_nothing(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    view.update(cx, |view, cx| {
        view.set_grid_lines(GridLines::new(false, false), cx);
        view.set_cell_borders(
            |_, column| match column.as_str() {
                "name" => CellBorders::new(true, false, false, false),
                _ => CellBorders::default(),
            },
            cx,
        );
    });
    settle(cx);
    let host = lines(&view, cx).len();
    let missing =
        Filter::Is { column: ColumnId::new("nope"), compare: Compare::Eq, value: Value::Int(1) };
    let every = BorderRule::new(missing, CellBorders::all());
    view.update(cx, |view, cx| view.set_border_rules(vec![small(), every], cx));
    settle(cx);
    assert_eq!(lines(&view, cx).len(), host + 2, "the host's and the rule's, not the bad rule's");
    assert_eq!(bordered(&view, cx), vec![4, 5]);
}
