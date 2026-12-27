// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Painters and editors registered by column type: every column of
//! the type takes them, a column's own comes first, a type with no
//! filter conditions refuses a filter however it was made.

extern crate ui as gpui;

mod common;

use std::rc::Rc;

use grid_core::{
    ColumnFilter, ColumnId, ColumnSpec, ColumnType, Compare, Condition, Filter, Table, Value,
    ViewQuery,
};
use grid_formats::{TypeEntry, TypeRegistry};
use grid_gpui::{
    AccessibleRole, CellPainter, EditorKind, GridState, GridView, Painter, PainterColors,
};
use ui::{AppContext as _, Bounds, Entity, Pixels, TestAppContext, VisualTestContext, Window};

struct Quiet;
struct Loud;

impl CellPainter for Loud {
    fn paint(&self, _: &Value, _: Bounds<Pixels>, _: PainterColors, _: &mut Window) {}

    fn spoken(&self, _: &Value, _: &str) -> String {
        "loud".to_owned()
    }
}

impl CellPainter for Quiet {
    fn paint(&self, _: &Value, _: Bounds<Pixels>, _: PainterColors, _: &mut Window) {}

    fn spoken(&self, _: &Value, _: &str) -> String {
        "quiet".to_owned()
    }
}

fn table() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("a", "A", ColumnType::Float).type_name("share"),
        ColumnSpec::new("b", "B", ColumnType::Float).type_name("share"),
        ColumnSpec::new("n", "N", ColumnType::Float),
        ColumnSpec::new("note", "Note", ColumnType::Text).type_name("sealed"),
        ColumnSpec::new("day", "Day", ColumnType::Date),
    ]);
    let row = [Value::Float(0.5), Value::Float(0.25), Value::Float(2.0), Value::text("x"), {
        Value::Date(1)
    }];
    table.push(&row).unwrap();
    table
}

fn registry() -> TypeRegistry {
    let mut types = TypeRegistry::new();
    types.register(TypeEntry::new("share", ColumnType::Float)).unwrap();
    types.register(TypeEntry::new("sealed", ColumnType::Text).conditions(&[])).unwrap();
    types
}

#[test]
fn a_painter_set_for_a_type_paints_every_column_of_it() {
    let mut cx = TestAppContext::single();
    let state = cx.new(|cx| GridState::new(table(), cx));
    state.update(&mut cx, |state, cx| {
        state.set_types(registry(), cx);
        state.set_type_painter("share", Some(Painter::Progress), cx);
        assert_eq!(state.painter(0), Painter::Progress);
        assert_eq!(state.painter(1), Painter::Progress);
        assert_eq!(state.painter(2), Painter::Number, "another type keeps its painter");
        // The column's own painter comes first.
        state.set_column_painter(ColumnId::new("b"), Some(Painter::Sparkline), cx);
        assert_eq!(state.painter(1), Painter::Sparkline);
        // A built-in type is named by its built-in ID.
        state.set_type_painter("number", Some(Painter::Progress), cx);
        assert_eq!(state.painter(2), Painter::Progress);
        state.set_type_painter("share", None, cx);
        assert_eq!(state.painter(0), Painter::Number, "taken away, the stored type's");
    });
}

#[test]
fn a_type_painter_for_an_unregistered_type_is_not_used() {
    let mut cx = TestAppContext::single();
    let state = cx.new(|cx| GridState::new(table(), cx));
    state.update(&mut cx, |state, cx| {
        // "share" is not registered yet: the column falls back to text.
        state.set_type_painter("share", Some(Painter::Progress), cx);
        assert_eq!(state.painter(0), Painter::Number);
        // Registered later, the painter applies.
        state.set_types(registry(), cx);
        assert_eq!(state.painter(0), Painter::Progress);
    });
}

#[ui::test]
fn a_crate_painter_for_a_type_is_heard_and_gives_way_to_the_columns(cx: &mut TestAppContext) {
    let (view, cx) = common::open_table(cx, table());
    view.update(cx, |view, cx| {
        view.describe_for_assistive_technology(true, cx);
        view.state().update(cx, |state, cx| {
            state.set_types(registry(), cx);
            state.set_type_cell_painter("share", Some(Rc::new(Quiet)), cx);
        })
    });
    common::settle(cx);
    let heard = |view: &Entity<GridView>, cx: &mut VisualTestContext, column: usize| {
        let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
        let node = nodes
            .iter()
            .find(|n| n.role == AccessibleRole::Cell && n.row == Some(0) && n.column == column);
        node.expect("a cell").value.clone()
    };
    assert_eq!(heard(&view, cx, 0), "quiet");
    assert_eq!(heard(&view, cx, 1), "quiet");
    assert_eq!(heard(&view, cx, 2), "2", "another type is heard as shown");
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.set_cell_painter(ColumnId::new("b"), Some(Rc::new(Loud)), cx);
        })
    });
    common::settle(cx);
    assert_eq!(heard(&view, cx, 1), "loud", "the column's own painter comes first");
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.set_type_cell_painter("share", None, cx))
    });
    common::settle(cx);
    assert_eq!(heard(&view, cx, 0), "0.5");
}

#[test]
fn an_editor_set_for_a_type_opens_when_it_fits() {
    let mut cx = TestAppContext::single();
    let state = cx.new(|cx| GridState::new(table(), cx));
    state.update(&mut cx, |state, cx| {
        state.set_types(registry(), cx);
        // A month does not fit a type stored as text.
        assert!(!state.set_type_editor("sealed", Some(EditorKind::Date), cx));
        // The plain line fits any type: a date column opens no month.
        assert!(state.set_type_editor("date", Some(EditorKind::Line), cx));
        state.click(grid_interact::Cell { row: 0, column: 4 }, false, false, cx);
        state.begin_edit(None, cx);
        assert_eq!(state.editor_kind(), Some(EditorKind::Line));
        assert_eq!(state.editor_month(), None);
        state.cancel_edit(cx);
        assert!(state.set_type_editor("date", None, cx));
        state.begin_edit(None, cx);
        assert_eq!(state.editor_kind(), Some(EditorKind::Date));
    });
}

#[test]
fn a_type_with_no_conditions_refuses_every_filter_on_it() {
    let mut cx = TestAppContext::single();
    let state = cx.new(|cx| GridState::new(table(), cx));
    state.update(&mut cx, |state, cx| {
        state.set_types(registry(), cx);
        let on_note = Filter::Is {
            column: ColumnId::new("note"),
            compare: Compare::Eq,
            value: Value::text("x"),
        };
        // By hand, in a query.
        let query = ViewQuery { filter: Some(on_note.clone()), ..Default::default() };
        state.set_query(query, cx);
        assert_eq!(state.query().filter, None, "the query was refused");
        // As a built filter.
        assert!(!state.set_built_filter(Some(on_note), cx));
        // As a column condition.
        let condition = Condition::Equals(Value::text("x"));
        let filter = ColumnFilter { column: ColumnId::new("note"), condition };
        assert!(!state.set_column_filter(&filter.column, Some(filter.condition.clone()), cx));
        // Another column filters as before.
        let on_n = Filter::Is {
            column: ColumnId::new("n"),
            compare: Compare::Gt,
            value: Value::Float(1.0),
        };
        assert!(state.set_built_filter(Some(on_n), cx));
    });
}
