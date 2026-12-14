// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A grid in a headless window, and the things a person does to it.
#![allow(dead_code)]

use grid_core::{ColumnSpec, ColumnType, Table, Value};
use grid_gpui::{GridState, GridView};
use grid_interact::Cell;
use ui::test::TestQueryExt as _;
use ui::{
    AppContext as _, Entity, Focusable as _, Modifiers, MouseButton, MouseDownEvent, MouseUpEvent,
    Role, TestAppContext, VisualTestContext, point, px,
};

pub fn table(rows: usize) -> Table {
    let specs = vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("team", "Team", ColumnType::Text),
        ColumnSpec::new("n", "N", ColumnType::Int),
    ];
    let mut table = Table::new(specs);
    for index in 0..rows {
        let team = ["core", "apps", "infra"][index % 3];
        let row = [
            Value::text(&format!("row {index:06}")),
            Value::text(team),
            Value::Int((rows - index) as i64),
        ];
        table.push(&row).unwrap();
    }
    table
}

pub fn open(cx: &mut TestAppContext, rows: usize) -> (Entity<GridView>, &mut VisualTestContext) {
    open_table(cx, table(rows))
}

/// A grid on a given table in a headless window.
pub fn open_table(
    cx: &mut TestAppContext,
    table: Table,
) -> (Entity<GridView>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let (view, vcx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| GridState::new(table, cx));
        let view = GridView::new(state, cx);
        let focus = view.focus_handle(cx);
        window.focus(&focus, cx);
        view
    });
    settle(vcx);
    (view, vcx)
}

pub fn settle(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
    cx.run_until_parked();
}

/// Draws, then delivers [`FRAMES`] frames the window asked for,
/// drawing after each, as a running window's display would. The layout
/// of one frame is what the next places its overlays by, so a test that
/// scrolls and looks at an overlay needs more than one frame.
///
/// The window asks for a frame after every frame it draws, so there is
/// no point at which it has settled to wait for: the count is fixed. A
/// test that needs more frames than that fails on its own assertion;
/// raise [`FRAMES`] then.
pub fn next_frames(cx: &mut VisualTestContext) {
    settle(cx);
    for _ in 0..FRAMES {
        if cx.update(|window, cx| window.simulate_next_frame(cx)) == 0 {
            break;
        }
        settle(cx);
    }
}

/// How many frames [`next_frames`] delivers after the first draw.
pub const FRAMES: usize = 3;

/// One more frame of something still moving: a running window asks
/// for it and is drawn again; here the view is told and drawn.
pub fn frame(view: &Entity<GridView>, cx: &mut VisualTestContext) {
    view.update(cx, |_, cx| cx.notify());
    settle(cx);
}

/// Presses keys. `secondary` stands for the platform's command
/// modifier.
pub fn keys(cx: &mut VisualTestContext, keystrokes: &str) {
    let modifier = if cfg!(target_os = "macos") { "cmd" } else { "ctrl" };
    cx.simulate_keystrokes(&keystrokes.replace("secondary", modifier));
    settle(cx);
}

pub fn active(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Cell {
    view.read_with(cx, |view, cx| view.state().read(cx).selection().active)
}

pub fn text(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    row: usize,
    column: usize,
) -> String {
    view.update(cx, |view, cx| view.state().update(cx, |state, _| state.cell_text(row, column)))
}

pub fn click(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    row: usize,
    column: usize,
    modifiers: Modifiers,
) {
    let bounds = view.read_with(cx, |view, _| view.cell_bounds(row, column)).unwrap();
    cx.simulate_click(bounds.origin + point(px(4.), px(4.)), modifiers);
    settle(cx);
}

/// Opens the menu over a cell with a secondary click and presses the
/// entry with the label given.
pub fn press_entry(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    cell: (usize, usize),
    label: &str,
) {
    let at = view.read_with(cx, |view, _| view.cell_bounds(cell.0, cell.1)).unwrap().center();
    cx.simulate_event(MouseDownEvent {
        position: at,
        button: MouseButton::Right,
        click_count: 1,
        ..Default::default()
    });
    cx.simulate_event(MouseUpEvent {
        position: at,
        button: MouseButton::Right,
        ..Default::default()
    });
    settle(cx);
    next_frames(cx);
    let entry = cx.update(|window, _| {
        let items = window.find_all_by_role(Role::MenuItem);
        let found = items.iter().find(|item| item.label() == Some(label));
        found.map(|item| item.bounds().center())
    });
    cx.simulate_click(entry.unwrap_or_else(|| panic!("the menu has {label}")), Modifiers::none());
    settle(cx);
}
