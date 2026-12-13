// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Tooltips over column titles, with their descriptions, and over cut
//! cells, in headless windows on the test executor's clock.

extern crate ui as gpui;

mod common;

use std::time::Duration;

use common::{open_table, settle};
use grid_core::{ColumnSpec, ColumnType, Table, Value};
use grid_gpui::{AccessibleRole, DescribeColumn, GridView};
use ui::base::TooltipDefaults;
use ui::{
    Entity, Focusable as _, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, Pixels,
    Point, TestAppContext, VisualTestContext, point, px,
};

const LONG: &str = "A title far too long to fit in a column of its starting width";

fn table(description: Option<&str>) -> Table {
    let mut city = ColumnSpec::new("city", "City", ColumnType::Text);
    if let Some(text) = description {
        city = city.description(text);
    }
    let specs = vec![
        city,
        ColumnSpec::new("long", LONG, ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ];
    let mut table = Table::new(specs);
    for index in 0..10 {
        let long = format!("{LONG} in row {index}");
        table.push(&[Value::text("Lyon"), Value::text(&long), Value::Int(index)]).unwrap();
    }
    table
}

fn hover(cx: &mut VisualTestContext, at: Point<Pixels>) {
    cx.simulate_event(MouseMoveEvent { position: at, ..Default::default() });
    settle(cx);
}

fn wait(cx: &mut VisualTestContext, delay: Duration) {
    cx.executor().advance_clock(delay);
    settle(cx);
}

fn delay(cx: &mut VisualTestContext) -> Duration {
    cx.update(|_, cx| TooltipDefaults::global(cx).show_delay())
}

fn tip(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Option<String> {
    view.read_with(cx, |view, _| view.tooltip_text())
}

fn title(view: &Entity<GridView>, cx: &mut VisualTestContext, column: usize) -> Point<Pixels> {
    view.read_with(cx, |view, _| view.header_point(column)).expect("in view")
}

fn cell(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    row: usize,
    column: usize,
) -> Point<Pixels> {
    let bounds = view.read_with(cx, |view, _| view.cell_bounds(row, column)).unwrap();
    bounds.origin + point(px(8.), px(6.))
}

#[ui::test]
fn a_cut_title_shows_whole_after_the_delay(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table(None));
    let delay = delay(cx);
    let at = title(&view, cx, 1);
    hover(cx, at);
    assert_eq!(tip(&view, cx), None, "not before the delay");
    wait(cx, delay / 2);
    assert_eq!(tip(&view, cx), None);
    wait(cx, delay);
    assert_eq!(tip(&view, cx).as_deref(), Some(LONG));
    // It is drawn, inside the window.
    let window = cx.update(|window, _| window.viewport_size());
    assert!(window.width > px(0.));
    // Moving off the title puts it away.
    let at = cell(&view, cx, 2, 2);
    hover(cx, at);
    assert_eq!(tip(&view, cx), None);
}

#[ui::test]
fn a_title_that_fits_with_no_description_has_none(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table(None));
    let delay = delay(cx);
    let at = title(&view, cx, 0);
    hover(cx, at);
    wait(cx, delay * 2);
    assert_eq!(tip(&view, cx), None);
}

#[ui::test]
fn a_description_shows_under_the_title(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table(Some("  Where the office is.  ")));
    let delay = delay(cx);
    let at = title(&view, cx, 0);
    hover(cx, at);
    wait(cx, delay);
    assert_eq!(tip(&view, cx).as_deref(), Some("City\nWhere the office is."));
}

#[ui::test]
fn leaving_before_the_delay_shows_nothing(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table(Some("Where the office is.")));
    let delay = delay(cx);
    let at = title(&view, cx, 0);
    hover(cx, at);
    wait(cx, delay / 2);
    let at = cell(&view, cx, 3, 0);
    hover(cx, at);
    wait(cx, delay * 2);
    assert_eq!(tip(&view, cx), None);
}

#[ui::test]
fn dragging_a_title_shows_no_tooltip(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table(Some("Where the office is.")));
    let delay = delay(cx);
    let from = title(&view, cx, 0);
    hover(cx, from);
    let left = MouseButton::Left;
    cx.simulate_event(MouseDownEvent {
        position: from,
        button: left,
        click_count: 1,
        ..Default::default()
    });
    let to = from + point(px(60.), px(0.));
    cx.simulate_event(MouseMoveEvent {
        position: to,
        pressed_button: Some(left),
        ..Default::default()
    });
    settle(cx);
    wait(cx, delay * 2);
    assert_eq!(tip(&view, cx), None, "none while the title is held");
    cx.simulate_event(MouseUpEvent {
        position: to,
        button: left,
        click_count: 1,
        ..Default::default()
    });
    settle(cx);
    assert_eq!(tip(&view, cx), None);
}

#[ui::test]
fn the_keyboard_shows_the_active_column_s_description_at_once(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table(Some("Where the office is.")));
    cx.update(|window, cx| {
        let focus = view.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
        window.dispatch_action(Box::new(DescribeColumn), cx);
    });
    settle(cx);
    assert_eq!(tip(&view, cx).as_deref(), Some("City\nWhere the office is."));
    // A press puts it away.
    let at = cell(&view, cx, 1, 1);
    cx.simulate_event(MouseDownEvent {
        position: at,
        button: MouseButton::Left,
        click_count: 1,
        ..Default::default()
    });
    settle(cx);
    assert_eq!(tip(&view, cx), None);
}

#[ui::test]
fn a_huge_description_is_cut(cx: &mut TestAppContext) {
    let huge = "word ".repeat(1 << 18);
    let (view, cx) = open_table(cx, table(Some(&huge)));
    let delay = delay(cx);
    let at = title(&view, cx, 0);
    hover(cx, at);
    wait(cx, delay);
    let shown = tip(&view, cx).expect("a tooltip");
    assert!(shown.chars().count() <= "City\n".len() + 1_001, "{}", shown.len());
    assert!(shown.ends_with('…'));
    // The shadow title carries it, cut the same way.
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    settle(cx);
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let header = nodes.iter().find(|node| node.role == AccessibleRole::ColumnHeader).unwrap();
    assert!(header.description.chars().count() <= 1_001 && header.description.ends_with('…'));
}

#[ui::test]
fn the_shadow_title_has_the_description(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table(Some("Where the office is.")));
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    settle(cx);
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let headers: Vec<_> =
        nodes.iter().filter(|node| node.role == AccessibleRole::ColumnHeader).collect();
    assert_eq!(headers[0].description, "Where the office is.");
    assert_eq!(headers[1].description, "");
}

#[ui::test]
fn cut_cells_show_their_text_unless_turned_off(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table(None));
    let delay = delay(cx);
    view.update(cx, |view, cx| view.set_cell_tooltips(false, cx));
    let at = cell(&view, cx, 4, 1);
    hover(cx, at);
    wait(cx, delay * 2);
    assert_eq!(tip(&view, cx), None, "turned off");
    view.update(cx, |view, cx| view.set_cell_tooltips(true, cx));
    let at = cell(&view, cx, 4, 0);
    hover(cx, at);
    wait(cx, delay * 2);
    assert_eq!(tip(&view, cx), None, "a cell that fits has none");
    let at = cell(&view, cx, 4, 1);
    hover(cx, at);
    wait(cx, delay);
    assert_eq!(tip(&view, cx), Some(format!("{LONG} in row 4")));
}
