// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Declared types in the view: their validation refuses an edit, a
//! validation that does not compile makes the column read-only with a
//! notice, live widgets are capped, and a widget's write is an edit
//! like any other.

use std::sync::Arc;

use grid_core::limits::MAX_LIVE_WIDGETS;
use grid_core::{ColumnId, ColumnSpec, ColumnType, RowId, Table, Value};
use grid_formats::{ExpressionEngine, TypeDeclaration, ValueCheck};
use grid_gpui::{GridEvent, GridState};
use ui::{AppContext as _, TestAppContext};

struct Engine;
struct Positive;

impl ValueCheck for Positive {
    fn check(&self, value: &Value) -> Result<(), String> {
        match value.as_f64() {
            Some(n) if n <= 0.0 => Err("must be positive".to_owned()),
            _ => Ok(()),
        }
    }
}

impl ExpressionEngine for Engine {
    fn compile(&self, expression: &str) -> Result<Arc<dyn ValueCheck>, String> {
        match expression {
            "positive" => Ok(Arc::new(Positive)),
            _ => Err("not an expression".to_owned()),
        }
    }
}

fn table(rows: usize) -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("score", "Score", ColumnType::Int).type_name("score"),
        ColumnSpec::new("odd", "Odd", ColumnType::Text).type_name("odd"),
    ]);
    for n in 0..rows {
        table.push(&[Value::Int(n as i64 + 1), Value::text("x")]).unwrap();
    }
    table
}

fn declare(state: &mut GridState, cx: &mut ui::Context<GridState>) {
    let score = TypeDeclaration::new("score", "integer").validation("positive").widget("dial");
    state.declare_type(&score, Some(&Engine), cx).unwrap();
    let odd = TypeDeclaration::new("odd", "text").validation("((");
    state.declare_type(&odd, Some(&Engine), cx).unwrap();
}

#[test]
fn the_declared_validation_refuses_an_edit_and_a_bad_one_makes_the_column_read_only() {
    let mut cx = TestAppContext::single();
    let state = cx.new(|cx| GridState::new(table(2), cx));
    let notices = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = notices.clone();
    cx.update(|cx| {
        cx.subscribe(&state, move |_, event: &GridEvent, _| {
            if let GridEvent::Notice(text) = event {
                seen.borrow_mut().push(text.clone());
            }
        })
        .detach();
    });
    state.update(&mut cx, |state, cx| {
        declare(state, cx);
        assert!(state.set_cell_text(0, 0, "7", cx).is_ok());
        let refused = state.set_cell_text(0, 0, "-2", cx).unwrap_err();
        assert!(refused.contains("must be positive"), "{refused}");
        assert_eq!(state.table().get(0, 0), Value::Int(7));
        assert!(!state.is_cell_editable(0, 1), "the bad validation's column is read-only");
        assert!(state.set_cell_text(0, 1, "y", cx).is_err());
        // The cell is still painted and read by its base type.
        assert_eq!(state.cell_text(0, 1), "x");
    });
    let notices = notices.borrow();
    assert!(notices.iter().any(|notice| notice.contains("read-only")), "{notices:?}");
}

#[test]
fn live_widgets_are_capped_and_write_as_edits() {
    let mut cx = TestAppContext::single();
    let state = cx.new(|cx| GridState::new(table(MAX_LIVE_WIDGETS + 1), cx));
    state.update(&mut cx, |state, cx| {
        declare(state, cx);
        let score = ColumnId::new("score");
        // Row IDs start at 1.
        for n in 1..=MAX_LIVE_WIDGETS as u64 {
            assert!(state.request_live_widget(RowId(n), &score, cx));
        }
        let last = RowId(MAX_LIVE_WIDGETS as u64 + 1);
        assert!(!state.request_live_widget(last, &score, cx), "past the cap");
        assert!(!state.request_live_widget(RowId(1), &ColumnId::new("odd"), cx), "no view");
        assert!(!state.request_live_widget(RowId(999), &score, cx), "no such row");
        state.release_live_widget(RowId(1), &score, cx);
        assert!(state.request_live_widget(last, &score, cx), "a freed slot");
        let widgets = state.live_widgets();
        assert_eq!(widgets.len(), MAX_LIVE_WIDGETS);
        let widget = widgets.last().unwrap();
        assert_eq!((widget.row, widget.widget.as_str()), (last, "dial"));
        assert_eq!(widget.value, Value::Int(MAX_LIVE_WIDGETS as i64 + 1));
        assert_eq!(widget.label, (MAX_LIVE_WIDGETS + 1).to_string());
        // The host action: an edit, refused like any.
        assert!(state.widget_write(last, &score, Value::Int(9), cx).is_ok());
        assert_eq!(state.live_widgets().last().unwrap().value, Value::Int(9));
        assert!(state.widget_write(last, &score, Value::text("9"), cx).is_err(), "wrong type");
        assert!(state.widget_write(last, &score, Value::Int(-1), cx).is_err(), "validation");
        assert!(state.widget_write(RowId(1), &score, Value::Int(5), cx).is_err(), "not live");
        state.undo(cx);
        assert_eq!(
            state.live_widgets().last().unwrap().value,
            Value::Int(MAX_LIVE_WIDGETS as i64 + 1)
        );
    });
}
