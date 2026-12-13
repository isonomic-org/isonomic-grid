// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Panels opened from the grid are drawn over the rest of the view,
//! the status bar included: in a short window the filter menu reaches
//! down past the cells, and a press on it is the menu's, not that of
//! the status bar's button under it.
//!
//! Found by the reference images (`docs/qa/snapshots.md`): the status
//! bar was drawn over the bottom of the filter menu and took presses
//! meant for it.

extern crate ui as gpui;

mod common;

use common::{click, keys, next_frames, open_table};
use grid_core::{ColumnId, ColumnSpec, ColumnType, Table, Value};
use ui::{Modifiers, TestAppContext, px, size};

fn cities() -> Table {
    let specs = vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("city", "City", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ];
    let mut table = Table::new(specs);
    let cities = ["Rabat", "Tanger", "Toronto", "Miami", "Buffalo", "Lisbon", "Zürich"];
    for at in 0..70 {
        let row = [
            Value::text(&format!("row {at}")),
            Value::text(cities[at % cities.len()]),
            Value::Int(at as i64),
        ];
        table.push(&row).unwrap();
    }
    table
}

#[ui::test]
fn the_filter_menus_buttons_are_over_the_status_bar(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, cities());
    cx.simulate_resize(size(px(720.), px(420.)));
    next_frames(cx);
    // A filter elsewhere puts a button on the status bar.
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let at_least = grid_core::Condition::AtLeast(Value::Int(1));
            state.set_column_filter(&ColumnId::new("n"), Some(at_least), cx)
        })
    });
    click(&view, cx, 0, 1, Modifiers::default());
    keys(cx, "alt-down");
    next_frames(cx);
    let apply = cx.debug_bounds("filter-apply").expect("Apply is drawn");
    let status = cx.update(|window, _| {
        use ui::test::TestWindowExt as _;
        window.find("grid-status-rows").bounds()
    });
    assert!(
        apply.bottom() > status.top(),
        "the menu reaches the status bar's row in this window: {apply:?} {status:?}"
    );

    // The status bar's own button lies under the menu here. A press
    // where both are drawn is the menu's, so the filters stay.
    let clear = cx.update(|window, _| {
        use ui::test::TestWindowExt as _;
        window.find("status-clear-filters").bounds()
    });
    let menu = cx.debug_bounds("filter-menu").expect("the menu is drawn");
    let both = clear.intersect(&menu);
    assert!(both.size.width > px(2.) && both.size.height > px(2.), "{clear:?} {menu:?}");
    cx.simulate_click(both.center(), Modifiers::none());
    next_frames(cx);
    let n_filtered = view.read_with(cx, |view, cx| {
        view.state().read(cx).column_filter(&ColumnId::new("n")).is_some()
    });
    assert!(n_filtered, "the press under the menu did not reach the status bar's button");
}
