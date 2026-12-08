// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The steps an app takes with a grid: load data, sort, filter,
//! select, edit, undo, and take the changes to save them.
//!
//! `cargo run -p grid-gpui --example demo` runs the steps without a
//! window and prints the view after each one. With `-- --window` it
//! runs them and then opens the grid in a window to carry on by hand.

extern crate ui as gpui;

use std::process::ExitCode;

use grid_core::{Change, Condition, Direction, Limits, Value};
use grid_formats::{ExportOptions, import_delimited};
use grid_gpui::{GridEvent, GridState, GridView};
use grid_interact::Cell;
use ui::component::ActiveTheme as _;
use ui::{
    App, AppContext as _, Bounds, Context, Entity, Focusable as _, HeadlessAppContext, IntoElement,
    ParentElement as _, Render, Styled as _, Window, WindowBounds, WindowOptions, div, px, size,
};

/// The data, as an app might read it from a file.
const ORDERS: &str = "\
order,customer,region,amount,placed,paid
1001,Amina,West,1250.50,2026-11-02,true
1002,Bruno,East,320.00,2026-11-03,false
1003,Chen,West,89.90,2026-11-03,true
1004,Dalia,North,2400.00,2026-11-05,true
1005,Emil,West,610.25,2026-11-07,false
1006,Farah,East,75.00,2026-11-08,true
1007,Goran,West,1480.00,2026-11-10,true
1008,Hana,North,505.10,2026-11-12,false
";

/// Columns by position, as `GridState` takes them.
const CUSTOMER: usize = 1;
const REGION: usize = 2;
const AMOUNT: usize = 3;

fn print_view(state: &mut GridState, step: &str) {
    println!("\n== {step}");
    let headers: Vec<String> =
        (0..state.column_count()).map(|column| state.header_text(column)).collect();
    println!("{}", headers.join(" | "));
    for row in 0..state.row_count() {
        let cells: Vec<String> =
            (0..state.column_count()).map(|column| state.cell_text(row, column)).collect();
        println!("{}", cells.join(" | "));
    }
    let status = state.status_text();
    let figures: Vec<String> =
        status.figures.iter().map(|(name, value)| format!("{name} {value}")).collect();
    println!(
        "-- {}{}",
        status.rows,
        if figures.is_empty() { String::new() } else { format!("; {}", figures.join(", ")) }
    );
}

/// Runs the steps on a grid's state. Returns why a step failed.
fn steps(state: &mut GridState, cx: &mut Context<GridState>) -> Result<(), String> {
    print_view(state, "Loaded");

    // Sort: the largest orders first.
    state.sort(AMOUNT, Some(Direction::Descending), cx);
    print_view(state, "Sorted by amount, largest first");

    // Filter: one region. A condition the column cannot take is refused.
    // Imported columns are named by position (`c0`, `c1`, ...), with
    // the header as their title.
    let region = state.table().specs()[REGION].id.clone();
    state.try_column_filter(&region, Some(Condition::Equals(Value::text("West"))), cx)?;
    print_view(state, "Filtered to the West region");

    // Select: the amounts of the first three rows; the status figures
    // follow the selection.
    state.click(Cell { row: 0, column: AMOUNT }, false, false, cx);
    state.click(Cell { row: 2, column: AMOUNT }, true, false, cx);
    print_view(state, "Selected three amounts");

    // Edit through the cell editor, as typing would, then directly.
    state.click(Cell { row: 0, column: CUSTOMER }, false, false, cx);
    state.begin_edit(None, cx);
    state.edit_line(|line| line.insert(" K."), cx);
    if !state.commit_edit(cx) {
        return Err("the edit was refused".into());
    }
    let edited = state.row_id(0).ok_or("no first row")?;
    state.set_cell_text(1, AMOUNT, "abc", cx).err().ok_or("text taken as an amount")?;
    state.set_cell_text(1, AMOUNT, "999.99", cx)?;
    print_view(state, "Renamed a customer and changed an amount");

    // Undo the amount; the rename stays.
    state.undo(cx);
    print_view(state, "Undid the amount");

    // Selection is held by row ID: clearing the filter keeps the
    // edited row active wherever it lands.
    state.clear_filters(cx);
    let active = state.selection().active;
    assert_eq!(state.row_id(active.row), Some(edited));
    print_view(state, "Cleared the filter; the edited row stays active");

    // Take what changed, to save it, and export the view.
    println!("\n== Changes to save");
    for change in state.take_changes() {
        if let Change::Cell { row, column, old, new } = change {
            println!("row {} {}: {old:?} -> {new:?}", row.0, column.as_str());
        } else {
            println!("{change:?}");
        }
    }
    println!("\n== The view as a file\n{}", state.export_text(ExportOptions::file()).text);
    Ok(())
}

fn load(cx: &mut App) -> Option<Entity<GridState>> {
    let table = match import_delimited(ORDERS, ',', Limits::default()) {
        Ok(table) => table,
        Err(error) => {
            eprintln!("could not load the orders: {error}");
            return None;
        }
    };
    let state = cx.new(|cx| GridState::new(table, cx));
    cx.subscribe(&state, |_, event: &GridEvent, _| match event {
        GridEvent::Refused(why) => println!("(refused: {why})"),
        GridEvent::Notice(what) => println!("(notice: {what})"),
        _ => {}
    })
    .detach();
    let outcome = state.update(cx, steps);
    if let Err(error) = outcome {
        eprintln!("a step failed: {error}");
        return None;
    }
    Some(state)
}

struct Page {
    grid: Entity<GridView>,
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.grid.clone())
    }
}

fn window() {
    ui::application().with_assets(ui::assets::Assets).run(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
        let Some(state) = load(cx) else {
            cx.quit();
            return;
        };
        cx.activate(true);
        let bounds = Bounds::centered(None, size(px(900.), px(420.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        let opened = ui::open_window(options, cx, |window, cx| {
            let grid = cx.new(|cx| GridView::new(state, cx));
            let focus = grid.read(cx).focus_handle(cx);
            window.focus(&focus, cx);
            cx.new(|_| Page { grid })
        });
        if opened.is_err() {
            eprintln!("could not open a window");
            cx.quit();
        }
    });
}

fn headless() -> HeadlessAppContext {
    HeadlessAppContext::new(ui::platform::current_platform(true).text_system())
}

fn main() -> ExitCode {
    if std::env::args().any(|arg| arg == "--window") {
        window();
        return ExitCode::SUCCESS;
    }
    let mut cx = headless();
    match cx.update(load) {
        Some(_) => ExitCode::SUCCESS,
        None => ExitCode::FAILURE,
    }
}

// `cargo test` runs the steps too (`test = true` in the manifest), so
// the demo keeps working as the grid changes.
#[test]
fn the_steps_run() {
    assert!(headless().update(load).is_some());
}
