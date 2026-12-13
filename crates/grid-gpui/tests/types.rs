// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Column types from the registry in a headless grid: a registered
//! type's width, alignment, text and parsing; an unknown one's
//! fallback.

use std::sync::Arc;

use grid_core::{ColumnSpec, ColumnType, ConditionKind, Table, Value};
use grid_formats::{Align, ParseError, TypeEntry, TypeRegistry};
use grid_gpui::GridState;
use ui::{AppContext as _, TestAppContext};

fn upper(value: &Value, _: &ColumnSpec) -> String {
    match value {
        Value::Custom(text) => text.to_uppercase(),
        _ => String::new(),
    }
}

fn lower(text: &str, spec: &ColumnSpec) -> Result<Value, ParseError> {
    if text.contains(' ') {
        return Err(ParseError { expected: spec.ty, text: text.to_owned() });
    }
    Ok(Value::Custom(Arc::from(text.to_lowercase())))
}

fn table() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("sku", "SKU", ColumnType::Custom).type_name("sku"),
        ColumnSpec::new("odd", "Odd", ColumnType::Custom).type_name("never-registered"),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ]);
    table
        .push(&[Value::Custom(Arc::from("ab-1")), Value::Custom(Arc::from("x")), Value::Int(2)])
        .unwrap();
    table
}

fn registry() -> TypeRegistry {
    let mut types = TypeRegistry::new();
    let sku = TypeEntry::new("sku", ColumnType::Custom)
        .display(upper)
        .parse(lower)
        .width_rems(6.0)
        .align(Align::End)
        .conditions(&[ConditionKind::IsEmpty]);
    types.register(sku).unwrap();
    types
}

#[test]
fn a_registered_type_sets_width_alignment_text_and_parsing() {
    let mut cx = TestAppContext::single();
    let state = cx.new(|cx| GridState::new(table(), cx));
    state.update(&mut cx, |state, cx| {
        // Before the type is registered the column is text, read-only.
        assert!(!state.is_numeric(0));
        assert!(!state.is_cell_editable(0, 0));
        state.set_types(registry(), cx);
        let typed = |ty| grid_core::type_width(&ty);
        assert_eq!(state.widths(), [6.0, typed(ColumnType::Text), typed(ColumnType::Int)]);
        assert!(state.is_numeric(0) && state.is_numeric(2) && !state.is_numeric(1));
        assert_eq!(state.cell_text(0, 0), "AB-1");
        assert_eq!(state.plain_text(0, 0), "ab-1");
        assert!(state.is_cell_editable(0, 0));
        state.set_cell_text(0, 0, "CD-2", cx).unwrap();
        assert_eq!(state.table().get(0, 0), Value::Custom(Arc::from("cd-2")));
        assert!(state.set_cell_text(0, 0, "two words", cx).is_err());
    });
}

#[test]
fn a_column_of_an_unknown_type_shows_text_and_is_read_only() {
    let mut cx = TestAppContext::single();
    let state = cx.new(|cx| GridState::new(table(), cx));
    state.update(&mut cx, |state, cx| {
        state.set_types(registry(), cx);
        assert_eq!(state.cell_text(0, 1), "x");
        assert!(!state.is_cell_editable(0, 1));
        assert!(state.set_cell_text(0, 1, "y", cx).is_err());
        assert_eq!(state.types().len(), 17);
    });
}

#[test]
fn two_thousand_columns_of_unknown_types_load_and_show_text() {
    let specs: Vec<ColumnSpec> = (0..2_000)
        .map(|n| {
            ColumnSpec::new(&format!("c{n}"), "C", ColumnType::Custom).type_name(&format!("t{n}"))
        })
        .collect();
    let mut table = Table::new(specs);
    let row: Vec<Value> = (0..2_000).map(|n| Value::Custom(Arc::from(format!("v{n}")))).collect();
    table.push(&row).unwrap();
    let mut cx = TestAppContext::single();
    let state = cx.new(|cx| GridState::new(table, cx));
    state.update(&mut cx, |state, cx| {
        state.set_types(TypeRegistry::new(), cx);
        assert_eq!(state.column_count(), 2_000);
        assert_eq!(state.cell_text(0, 1_999), "v1999");
        assert!(!state.is_cell_editable(0, 1_999));
    });
}

#[test]
fn a_column_of_times_of_day_shows_and_reads_a_clock() {
    let spec = ColumnSpec::new("at", "Opens", ColumnType::Duration)
        .type_name(grid_formats::TIME_OF_DAY_TYPE);
    let mut table = Table::new(vec![spec]);
    table.push(&[Value::Duration(9 * 3_600_000_000)]).unwrap();
    let mut cx = TestAppContext::single();
    let state = cx.new(|cx| GridState::new(table, cx));
    state.update(&mut cx, |state, cx| {
        assert_eq!(state.cell_text(0, 0), "09:00");
        assert_eq!(state.plain_text(0, 0), "09:00:00");
        assert!(state.is_numeric(0));
        state.set_cell_text(0, 0, "9:30 pm", cx).unwrap();
        assert_eq!(state.table().get(0, 0), Value::Duration(21 * 3_600_000_000 + 1_800_000_000));
        assert_eq!(state.cell_text(0, 0), "21:30");
        assert!(state.set_cell_text(0, 0, "25:00", cx).is_err());
    });
}
