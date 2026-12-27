// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Typing a percent or an amount in its shown form into a cell.

use grid_core::{ColumnSpec, ColumnType, Decimal, Format, Table, Value};
use grid_gpui::GridState;
use ui::{AppContext as _, TestAppContext};

#[test]
fn typing_a_percent_stores_its_share_and_shows_the_percent() {
    let mut table = Table::new(vec![
        ColumnSpec::new("p", "P", ColumnType::Float).format(Format::Percent { decimals: 1 }),
        ColumnSpec::new("m", "M", ColumnType::Decimal)
            .format(Format::Currency { symbol: "$".into(), decimals: 2 }),
    ]);
    table.push(&[Value::Null, Value::Null]).unwrap();
    let mut cx = TestAppContext::single();
    let state = cx.new(|cx| GridState::new(table, cx));
    state.update(&mut cx, |state, cx| {
        state.set_cell_text(0, 0, "12.5%", cx).unwrap();
        assert_eq!(state.table().get(0, 0), Value::Float(0.125));
        assert_eq!(state.cell_text(0, 0), "12.5%");
        assert!(state.is_numeric(0) && state.is_numeric(1));
        state.set_cell_text(0, 1, "(1,234.50)", cx).unwrap();
        assert_eq!(
            state.table().get(0, 1),
            Value::Decimal(Decimal { mantissa: -123_450, scale: 2 })
        );
        assert_eq!(state.cell_text(0, 1), "-$1,234.50");
        assert!(state.set_cell_text(0, 1, "€5", cx).is_err());
    });
}

#[test]
fn a_currency_type_shows_and_reads_its_own_style() {
    let spec = ColumnSpec::new("m", "M", ColumnType::Decimal)
        .type_name("currency(code=EUR, separators=dot-comma, symbol=after, negative=parens)");
    let mut table = Table::new(vec![spec]);
    table.push(&[Value::Null]).unwrap();
    let mut cx = TestAppContext::single();
    let state = cx.new(|cx| GridState::new(table, cx));
    state.update(&mut cx, |state, cx| {
        assert!(state.is_numeric(0) && state.is_cell_editable(0, 0));
        state.set_cell_text(0, 0, "(1.234,50 €)", cx).unwrap();
        assert_eq!(
            state.table().get(0, 0),
            Value::Decimal(Decimal { mantissa: -123_450, scale: 2 })
        );
        assert_eq!(state.cell_text(0, 0), "(1.234,50 €)");
        assert!(state.set_cell_text(0, 0, "$5", cx).is_err(), "another currency");
    });
}
