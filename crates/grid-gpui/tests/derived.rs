// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Derived columns in the view.

extern crate ui as gpui;

mod common;

use common::{open_table, settle, text};
use grid_core::*;
use grid_gpui::{DERIVE_ERROR_TEXT, GridState, GridView};
use ui::{Entity, TestAppContext, VisualTestContext};

fn full_name(inputs: &[Value]) -> Value {
    let part = |at: usize| inputs.get(at).and_then(Value::as_str).unwrap_or("");
    Value::text(format!("{} {}", part(0), part(1)).trim())
}

fn table(register: bool) -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("first", "First", ColumnType::Text),
        ColumnSpec::new("last", "Last", ColumnType::Text),
        ColumnSpec::new("full", "Full name", ColumnType::Text)
            .derived("app.full", &["first", "last"]),
    ]);
    if register {
        let entry = DerivedEntry::new("Full name", ColumnType::Text, full_name);
        assert!(table.register_derived("app.full", entry).is_ok());
    }
    table.push(&[Value::text("Ada"), Value::text("Lovelace")]).ok();
    table
}

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    settle(cx);
    out
}

#[ui::test]
fn editing_an_input_updates_the_derived_cell(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table(true));
    assert_eq!(text(&view, cx, 0, 2), "Ada Lovelace");
    assert_eq!(with(&view, cx, |state, cx| state.set_cell_text(0, 0, "Augusta", cx)), Ok(()));
    assert_eq!(text(&view, cx, 0, 2), "Augusta Lovelace");
    // The derived cell itself takes no typing.
    assert!(with(&view, cx, |state, cx| state.set_cell_text(0, 2, "typed", cx)).is_err());
}

#[ui::test]
fn an_unregistered_derivation_shows_an_error_and_does_not_sort(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table(false));
    assert_eq!(text(&view, cx, 0, 2), DERIVE_ERROR_TEXT);
    let mut saved = with(&view, cx, |state, _| state.view_state());
    saved.query.sort = vec![SortKey::new("full", Direction::Ascending)];
    let skipped = with(&view, cx, |state, cx| state.set_view_state(&saved, cx));
    assert!(skipped.contains(&Skipped::SortKey(ColumnId::new("full"))), "{skipped:?}");
    assert_eq!(text(&view, cx, 0, 0), "Ada");
}

fn split_name(value: &Value, _: &[Value]) -> Option<Vec<Value>> {
    let (first, last) = value.as_str()?.trim().split_once(' ')?;
    Some(vec![Value::text(first), Value::text(last.trim())])
}

#[ui::test]
fn a_derived_column_with_a_setter_takes_typing_and_undoes_it(cx: &mut TestAppContext) {
    let mut table = Table::new(vec![
        ColumnSpec::new("first", "First", ColumnType::Text),
        ColumnSpec::new("last", "Last", ColumnType::Text),
        ColumnSpec::new("full", "Full name", ColumnType::Text)
            .derived("app.full", &["first", "last"])
            .read_only(false),
    ]);
    let entry = DerivedEntry::new("Full name", ColumnType::Text, full_name).with_setter(split_name);
    assert!(table.register_derived("app.full", entry).is_ok());
    table.push(&[Value::text("Ada"), Value::text("Byron")]).ok();
    let (view, cx) = open_table(cx, table);
    assert!(with(&view, cx, |state, _| state.is_cell_editable(0, 2)));
    assert_eq!(with(&view, cx, |state, cx| state.set_cell_text(0, 2, "Ada Lovelace", cx)), Ok(()));
    assert_eq!(text(&view, cx, 0, 1), "Lovelace");
    assert_eq!(text(&view, cx, 0, 2), "Ada Lovelace");
    // What the setter refuses is said, and changes nothing.
    assert!(with(&view, cx, |state, cx| state.set_cell_text(0, 2, "Ada", cx)).is_err());
    assert_eq!(text(&view, cx, 0, 2), "Ada Lovelace");
    with(&view, cx, |state, cx| state.undo(cx));
    assert_eq!(text(&view, cx, 0, 1), "Byron");
    assert_eq!(text(&view, cx, 0, 2), "Ada Byron");
}
