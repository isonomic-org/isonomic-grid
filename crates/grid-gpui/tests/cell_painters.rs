// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Painters a crate registers for a column: they draw each cell that
//! holds a value, are heard as they say, fit their column by their own
//! measure, and give way to the built-in painter when taken away.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{open_table, settle};
use grid_core::{ColumnId, ColumnSpec, ColumnType, Table, Value};
use grid_gpui::{AccessibleRole, CellPainter, FitColumn, GridView, PainterColors};
use grid_interact::Cell;
use ui::{Bounds, Entity, Pixels, TestAppContext, VisualTestContext, Window, fill};

/// Draws a swatch, says "level N" and wants 3 rems; notes each value
/// it drew.
struct Level {
    drawn: Rc<RefCell<Vec<Value>>>,
}

impl CellPainter for Level {
    fn paint(
        &self,
        value: &Value,
        area: Bounds<Pixels>,
        colors: PainterColors,
        window: &mut Window,
    ) {
        self.drawn.borrow_mut().push(value.clone());
        window.paint_quad(fill(area, colors.ink));
    }

    fn spoken(&self, value: &Value, _shown: &str) -> String {
        match value {
            Value::Int(n) => format!("level {n}"),
            _ => "no level".to_owned(),
        }
    }

    fn measure(&self, _value: &Value, _text: Pixels, _line: Pixels, rem: Pixels) -> Pixels {
        rem * 3.0
    }

    fn hides_text(&self) -> bool {
        true
    }
}

fn table() -> Table {
    let specs = vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("level", "Level of the thing measured", ColumnType::Int),
    ];
    let mut table = Table::new(specs);
    for (name, level) in [("a", Value::Int(3)), ("b", Value::Null), ("c", Value::Int(123_456_789))]
    {
        table.push(&[Value::text(name), level]).unwrap();
    }
    table
}

fn open(
    cx: &mut TestAppContext,
) -> (Entity<GridView>, &mut VisualTestContext, Rc<RefCell<Vec<Value>>>) {
    let (view, cx) = open_table(cx, table());
    let drawn = Rc::new(RefCell::new(Vec::new()));
    let painter = Rc::new(Level { drawn: drawn.clone() });
    view.update(cx, |view, cx| {
        view.describe_for_assistive_technology(true, cx);
        view.state().update(cx, |state, cx| {
            state.set_cell_painter(ColumnId::new("level"), Some(painter), cx)
        })
    });
    settle(cx);
    (view, cx, drawn)
}

#[ui::test]
fn a_registered_painter_draws_each_cell_with_a_value(cx: &mut TestAppContext) {
    let (view, cx, drawn) = open(cx);
    let seen = drawn.borrow().clone();
    assert!(seen.contains(&Value::Int(3)) && seen.contains(&Value::Int(123_456_789)));
    assert!(!seen.contains(&Value::Null), "a null cell draws nothing");
    assert_eq!(view.update(cx, |view, cx| view.drawn_text(0, 0, cx)).as_deref(), Some("a"));
}

#[ui::test]
fn a_registered_painter_is_heard_as_it_says(cx: &mut TestAppContext) {
    let (view, cx, _) = open(cx);
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let value = |row: usize| {
        let node = nodes
            .iter()
            .find(|n| n.role == AccessibleRole::Cell && n.row == Some(row) && n.column == 1)
            .expect("a cell");
        node.value.clone()
    };
    assert_eq!(value(0), "level 3");
    assert_eq!(value(2), "level 123456789");
    assert_eq!(value(1), "empty", "a null cell is heard as empty");
}

#[ui::test]
fn a_registered_painter_fits_by_its_measure_and_gives_way(cx: &mut TestAppContext) {
    let (view, cx, drawn) = open(cx);
    // Fit the level column: its long title is wider than 3 rems, so
    // fitting is by the title; a narrow title fits by the measure.
    view.update(cx, |view, cx| {
        view.state()
            .update(cx, |state, cx| state.click(Cell { row: 0, column: 1 }, false, false, cx))
    });
    settle(cx);
    cx.dispatch_action(FitColumn);
    settle(cx);
    let titled = view.read_with(cx, |view, cx| view.state().read(cx).widths()[1]);
    assert!(titled > 5.0, "{titled} rems: the title is wider than the drawing");

    // Taken away, the built-in painter draws the number again.
    view.update(cx, |view, cx| {
        view.state()
            .update(cx, |state, cx| state.set_cell_painter(ColumnId::new("level"), None, cx))
    });
    drawn.borrow_mut().clear();
    settle(cx);
    assert!(drawn.borrow().is_empty());
    assert_eq!(view.update(cx, |view, cx| view.drawn_text(0, 1, cx)).as_deref(), Some("3"));
}

#[ui::test]
fn the_measure_is_used_when_wider_than_the_title(cx: &mut TestAppContext) {
    let specs = vec![ColumnSpec::new("l", "L", ColumnType::Int)];
    let mut table = Table::new(specs);
    table.push(&[Value::Int(1)]).unwrap();
    let (view, cx) = open_table(cx, table);
    let painter = Rc::new(Level { drawn: Rc::new(RefCell::new(Vec::new())) });
    view.update(cx, |view, cx| {
        view.state()
            .update(cx, |state, cx| state.set_cell_painter(ColumnId::new("l"), Some(painter), cx))
    });
    settle(cx);
    cx.dispatch_action(FitColumn);
    settle(cx);
    let width = view.read_with(cx, |view, cx| view.state().read(cx).widths()[0]);
    assert!((3.0..5.0).contains(&width), "{width} rems: 3 rems and the padding");
}
