// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! In a narrow window the status bar keeps its buttons whole and inside
//! the window; the selection's figures give way, cut at the bar's end.

extern crate ui as gpui;

mod common;

use common::{click, next_frames, open_table};
use grid_core::{ColumnId, ColumnSpec, ColumnType, Table, Value};
use ui::test::TestWindowExt as _;
use ui::{Bounds, Modifiers, Pixels, TestAppContext, VisualTestContext, px, size};

fn numbers() -> Table {
    let specs = vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ];
    let mut table = Table::new(specs);
    for at in 0..40 {
        table.push(&[Value::text(&format!("row {at}")), Value::Int(1_000_000 + at)]).unwrap();
    }
    table
}

fn bounds(cx: &mut VisualTestContext, id: &'static str) -> Bounds<Pixels> {
    cx.update(|window, _| window.find(id).bounds())
}

#[ui::test]
fn a_narrow_status_bar_keeps_its_button_whole(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, numbers());
    cx.simulate_resize(size(px(1400.), px(420.)));
    next_frames(cx);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let at_least = grid_core::Condition::AtLeast(Value::Int(1));
            state.set_column_filter(&ColumnId::new("n"), Some(at_least), cx)
        })
    });
    // A range of numbers puts its count, sum, average, min and max on the bar.
    click(&view, cx, 0, 1, Modifiers::default());
    click(&view, cx, 6, 1, Modifiers::shift());
    next_frames(cx);
    let wide = bounds(cx, "status-clear-filters");

    for width in [760., 640., 520.] {
        cx.simulate_resize(size(px(width), px(420.)));
        next_frames(cx);
        let clear = bounds(cx, "status-clear-filters");
        assert_eq!(clear.size, wide.size, "at {width}: the button is squeezed");
        assert!(clear.right() <= px(width), "at {width}: the button is past the edge");
        let figures = bounds(cx, "grid-status-figures");
        assert!(figures.right() <= px(width), "at {width}: figures past the edge {figures:?}");
        assert!(figures.left() >= clear.right(), "at {width}: figures over the button");
    }
}
