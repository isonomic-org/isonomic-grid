// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Each column type's painter, and those a host sets: every one draws
//! null, good and bad values without panicking, bars and lines of
//! numbers draw no text, and assistive technology hears each in words.

extern crate ui as gpui;

mod common;

use common::{open_table, settle};
use grid_core::{ColumnId, ColumnSpec, ColumnType, Table, Value};
use grid_gpui::{AccessibleRole, GridView, Painter};
use ui::{Entity, TestAppContext, VisualTestContext};

fn table() -> Table {
    let specs = vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
        ColumnSpec::new("done", "Done", ColumnType::Bool),
        ColumnSpec::new("tags", "Tags", ColumnType::Choices).choices(&["red", "green", "blue"]),
        ColumnSpec::new("day", "Day", ColumnType::Date),
        ColumnSpec::new("part", "Part", ColumnType::Float),
        ColumnSpec::new("trend", "Trend", ColumnType::Text),
    ];
    let mut table = Table::new(specs);
    let rows = [
        [
            Value::text("a"),
            Value::Int(3),
            Value::Bool(true),
            Value::Choices(vec![0, 2]),
            Value::Date(19_000),
            Value::Float(0.6),
            Value::text("1, 5, 2, 8"),
        ],
        [Value::Null, Value::Null, Value::Null, Value::Null, Value::Null, Value::Null, Value::Null],
        [
            Value::text("a very long name that does not fit in its cell at all, not even close"),
            Value::Int(i64::MIN),
            Value::Bool(false),
            Value::Choices(vec![0, 1, 2, 0, 1, 2, 0, 1, 2]),
            Value::Date(-1),
            Value::Float(f64::NAN),
            Value::text("not numbers"),
        ],
        [
            Value::text(""),
            Value::Int(0),
            Value::Bool(true),
            Value::Choices(Vec::new()),
            Value::Date(0),
            Value::Float(42.0),
            Value::text("7"),
        ],
    ];
    for row in rows {
        table.push(&row).unwrap();
    }
    table
}

fn open(cx: &mut TestAppContext) -> (Entity<GridView>, &mut VisualTestContext) {
    let (view, cx) = open_table(cx, table());
    view.update(cx, |view, cx| {
        view.describe_for_assistive_technology(true, cx);
        view.state().update(cx, |state, cx| {
            state.set_column_painter(ColumnId::new("part"), Some(Painter::Progress), cx);
            state.set_column_painter(ColumnId::new("trend"), Some(Painter::Sparkline), cx);
        })
    });
    settle(cx);
    (view, cx)
}

#[ui::test]
fn columns_get_a_painter_by_type_or_the_hosts(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let painters = view.read_with(cx, |view, cx| {
        let state = view.state().read(cx);
        (0..7).map(|column| state.painter(column)).collect::<Vec<_>>()
    });
    assert_eq!(
        painters,
        [
            Painter::Text,
            Painter::Number,
            Painter::Check,
            Painter::Pills,
            Painter::Date,
            Painter::Progress,
            Painter::Sparkline
        ]
    );
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.set_column_painter(ColumnId::new("part"), None, cx);
            assert_eq!(state.painter(5), Painter::Number, "back to its type's");
        })
    });
}

#[ui::test]
fn every_painter_draws_null_good_and_bad_values(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    // Drawn twice, as frames go, with every cell in view.
    settle(cx);
    for row in 0..4 {
        for column in 0..7 {
            assert!(view.read_with(cx, |view, _| view.cell_bounds(row, column)).is_some());
        }
    }
    // Choices still draw their labels, over their pills.
    let tags = view.update(cx, |view, cx| view.drawn_text(0, 3, cx));
    assert_eq!(tags.as_deref(), Some("red, blue"));
}

#[ui::test]
fn painters_speak_their_values(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let value = |row: usize, column: usize| {
        let node = nodes
            .iter()
            .find(|n| n.role == AccessibleRole::Cell && n.row == Some(row) && n.column == column)
            .unwrap();
        node.value.clone()
    };
    assert_eq!(value(0, 5), "60 percent");
    assert_eq!(value(2, 5), "not a number");
    assert_eq!(value(3, 5), "100 percent");
    assert_eq!(value(0, 2), "checked");
    assert_eq!(value(2, 2), "not checked");
    assert_eq!(value(0, 6), "1, 5, 2, 8");
    // A date is heard with its month named, never as digits alone.
    assert_eq!(value(0, 4), "8 January 2022");
    assert_eq!(value(2, 4), "31 December 1969");
    for column in 0..7 {
        assert!(!value(0, column).is_empty(), "column {column} says something");
        assert_eq!(value(1, column), "empty", "a null cell is heard as empty");
    }
}

#[ui::test]
fn choices_past_the_edge_end_in_a_count(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    settle(cx);
    let count = |cx: &mut VisualTestContext, row| {
        view.update(cx, |view, cx| view.drawn_pill_count(row, 3, cx))
    };
    // Nine choices in a narrow cell: some pills, then a count of the rest.
    let left_out = count(cx, 2).expect("a count after the pills");
    assert!((1..9).contains(&left_out), "{left_out} of 9 left out");
    // Two that fit have no count.
    assert_eq!(count(cx, 0), None);
    // Wide enough for all of them, none is counted.
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.set_width(3, 60.0, cx)));
    settle(cx);
    assert_eq!(count(cx, 2), None);
    // Narrower, more are counted.
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.set_width(3, 6.0, cx)));
    settle(cx);
    let narrow = count(cx, 2).expect("a count in a narrow cell");
    assert!(narrow >= left_out, "{narrow} left out at 6 rem, {left_out} before");
}
