// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Renders the grid offscreen with the real renderer and saves a PNG.
//! Needs a GPU or a software Vulkan driver.
//!
<<<<<<< HEAD
//! `cargo run -p grid-gpui --example screenshot -- grid.png [grouped|pinned|filter|builder|paged]`
=======
//! `cargo run -p grid-gpui --example screenshot -- grid.png [grouped|pinned|filter|builder|date]`
>>>>>>> origin/main

extern crate ui as gpui;

use std::process::ExitCode;
use std::sync::Arc;

use grid_core::{ColumnId, ColumnSpec, ColumnType, Table, Value};
use grid_gpui::{GridState, GridView};
use grid_interact::Cell;
use grid_query::{DelayedSource, MemorySource, PagedConfig};
use ui::assets::Assets;
use ui::component::ActiveTheme as _;
use ui::test::TestWindowExt as _;
use ui::{
    AppContext as _, Bounds, Context, Entity, Focusable as _, HeadlessAppContext, IntoElement,
    ParentElement as _, Render, Styled as _, Window, WindowBounds, WindowOptions, div, px, size,
};

fn table() -> Table {
    let specs = vec![
        ColumnSpec::new("customer", "Customer", ColumnType::Text),
        ColumnSpec::new("city", "City", ColumnType::Text),
        ColumnSpec::new("orders", "Orders", ColumnType::Int),
        ColumnSpec::new("revenue", "Revenue", ColumnType::Float),
        ColumnSpec::new("since", "Since", ColumnType::Date),
        ColumnSpec::new("active", "Active", ColumnType::Bool),
    ];
    let cities = ["Rabat", "Tanger", "Toronto", "Miami", "Buffalo", "Lisbon", "Zürich"];
    let mut table = Table::new(specs);
    let mut seed = 0x2545_F491_4F6C_DD1Du64;
    for index in 0..100_000 {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        let revenue = if seed.is_multiple_of(29) {
            Value::Null
        } else {
            Value::Float((seed >> 20) as f64 % 90_000.0 / 100.0)
        };
        let row = [
            Value::text(&format!("Customer {:05}", index + 1)),
            Value::text(cities[(seed >> 8) as usize % cities.len()]),
            Value::Int((seed >> 16) as i64 % 400),
            revenue,
            Value::Date(17_000 + (seed >> 32) as i32 % 3_700),
            Value::Bool(!seed.is_multiple_of(3)),
        ];
        let _ = table.push(&row);
    }
    table
}

struct Host {
    grid: Entity<GridView>,
}

impl Render for Host {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.grid.clone())
    }
}

fn main() -> ExitCode {
    let out = std::env::args().nth(1).unwrap_or_else(|| "grid.png".to_owned());
    let mode = std::env::args().nth(2).unwrap_or_default();
    let (grouped, pinned) = (mode == "grouped", mode == "pinned");
    // Rows behind a source that has answered for the first few only.
    let paged = (mode == "paged").then(|| DelayedSource::new(MemorySource::new(table()), 100));
    let remote = paged.clone();
    let mut cx = HeadlessAppContext::with_platform(
        ui::platform::current_platform(true).text_system(),
        Arc::new(Assets),
        ui::platform::current_headless_renderer,
    );
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds {
            origin: Default::default(),
            size: size(px(980.), px(560.)),
        })),
        focus: false,
        show: false,
        ..Default::default()
    };
    let kept: std::rc::Rc<std::cell::RefCell<Option<Entity<GridView>>>> = Default::default();
    let keep = kept.clone();
    let opened = cx.update(|cx| {
        ui::open_window(options, cx, |window, cx| {
            let blocks = PagedConfig { block_rows: 8, overscan_rows: 0, ..Default::default() };
            let state = cx.new(|cx| match remote {
                Some(remote) => GridState::paged_with(Box::new(remote), blocks, cx),
                None => GridState::new(table(), cx),
            });
            state.update(cx, |state, cx| {
                if state.is_paged() {
                    state.click(Cell { row: 2, column: 1 }, false, false, cx);
                } else if grouped {
                    state.group_by(vec![ColumnId::new("city")], cx);
                    state.toggle_group(1, cx);
                } else if pinned {
                    // The first column and the first and last rows stay
                    // put; the rest is scrolled under them.
                    for column in 1..6 {
                        state.set_width(column, 16.0, cx);
                    }
                    state.pin_columns(1, 0, cx);
                    state.pin_rows(1, 1, cx);
                    state.scroll_to(250.0, 1_000.0, cx);
                    state.click(Cell { row: 33, column: 2 }, false, false, cx);
                } else if mode != "date" {
                    // Revenue, highest first; then a selected range.
                    // The date mode opens its editor after the first frame.
                    state.sort_by(3, cx);
                    state.sort_by(3, cx);
                    state.click(Cell { row: 2, column: 1 }, false, false, cx);
                    state.click(Cell { row: 5, column: 3 }, true, false, cx);
                }
            });
            let grid = cx.new(|cx| GridView::new(state, cx));
            *keep.borrow_mut() = Some(grid.clone());
            let focus = grid.read(cx).focus_handle(cx);
            window.focus(&focus, cx);
            cx.new(|_| Host { grid })
        })
    });
    let Ok((handle, _)) = opened else {
        eprintln!("could not open an offscreen window");
        return ExitCode::FAILURE;
    };
    let _ = cx.update_window(handle, |_, window, cx| window.render_frame(cx));
    if let (Some(remote), Some(grid)) = (&paged, kept.borrow().clone()) {
        // The first frame asked for rows; the answer is the first block.
        remote.advance(100);
        let _ = cx.update_window(handle, |_, window, cx| {
            grid.update(cx, |grid, cx| {
                grid.state().update(cx, |state, cx| state.poll_source(100, cx));
            });
            window.render_frame(cx);
        });
    }
    // The menus open over a drawn grid, under the header they belong to.
    if mode == "filter" || mode == "builder" || mode == "date" {
        let grid = kept.borrow().clone();
        let _ = cx.update_window(handle, |_, window, cx| {
            let Some(grid) = grid else { return };
            grid.update(cx, |grid, cx| {
                grid.state().update(cx, |state, cx| {
                    state.set_column_filter(
                        &ColumnId::new("orders"),
                        Some(grid_core::Condition::AtLeast(Value::Int(100))),
                        cx,
                    );
                    state.click(Cell { row: 1, column: 2 }, false, false, cx);
                    state.click(Cell { row: 6, column: 3 }, true, false, cx);
                    if mode == "date" {
                        // A date cell's editor, with its month under it.
                        state.click(Cell { row: 2, column: 4 }, false, false, cx);
                        state.begin_edit(None, cx);
                    }
                });
                if mode == "filter" {
                    grid.open_filter_menu(1, window, cx);
                }
            });
            if mode == "builder" {
                window.dispatch_action(Box::new(grid_gpui::BuildFilter), cx);
            }
        });
        let _ = cx.update_window(handle, |_, window, cx| window.render_frame(cx));
    }
    match cx.capture_screenshot(handle) {
        Ok(image) => match image.save(&out) {
            Ok(()) => {
                println!("wrote {out}");
                ExitCode::SUCCESS
            }
            Err(error) => {
                eprintln!("could not write {out}: {error}");
                ExitCode::FAILURE
            }
        },
        Err(error) => {
            eprintln!("offscreen rendering is not available: {error}");
            ExitCode::FAILURE
        }
    }
}
