// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A grid over ten million rows that live elsewhere: a source that
//! answers a moment after it is asked, as a database or a service
//! does. Rows draw as placeholders until they arrive, and an edit is
//! pending until the source has taken it.
//!
//! `cargo run -p grid-gpui --example paged`
//!
//! What a host writes is `Remote` below: the columns, what the source
//! can do, `start` to take a request and `poll` to hand back the
//! answers that are in. Here the answers come from arithmetic after a
//! delay; in an app `start` would send a query and `poll` would drain
//! the replies received.

extern crate ui as gpui;

use std::cell::Cell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

use grid_core::{
    Capabilities, Change, ColumnSpec, ColumnType, Count, Edit, Page, PageRequest, PageRow,
    PagedSource, RequestId, RowId, SourceError, SourceReply, SourceRequest, Value,
};
use grid_gpui::{GridState, GridView};
use ui::assets::Assets;
use ui::component::ActiveTheme as _;
use ui::{
    AppContext as _, Bounds, Context, Entity, Focusable as _, IntoElement, ParentElement as _,
    Render, Styled as _, Task, Window, WindowBounds, WindowOptions, div, px, size,
};

const ROWS: usize = 10_000_000;
/// How long the source takes to answer, in milliseconds.
const LATENCY: u64 = 120;

/// A source of rows worked out from their position, with the cells
/// edited so far kept beside them.
struct Remote {
    schema: Vec<ColumnSpec>,
    /// The host's clock, in milliseconds.
    clock: Rc<Cell<u64>>,
    /// Requests begun, with when each answer is in.
    waiting: Vec<(u64, RequestId, SourceRequest)>,
    edited: HashMap<(RowId, usize), Value>,
}

impl Remote {
    fn new(clock: Rc<Cell<u64>>) -> Self {
        let schema = vec![
            ColumnSpec::new("order", "Order", ColumnType::Int).read_only(true),
            ColumnSpec::new("customer", "Customer", ColumnType::Text),
            ColumnSpec::new("units", "Units", ColumnType::Int),
            ColumnSpec::new("shipped", "Shipped", ColumnType::Bool),
        ];
        Self { schema, clock, waiting: Vec::new(), edited: HashMap::new() }
    }

    /// The row at a position. Its ID is its position plus one, for
    /// good: nothing here adds or removes rows.
    fn row(&self, position: usize) -> PageRow {
        let id = RowId(position as u64 + 1);
        let made = [
            Value::Int(position as i64 + 1),
            Value::text(&format!("Customer {:04}", position.wrapping_mul(2_654_435_761) % 9_973)),
            Value::Int((position.wrapping_mul(40_503) % 97) as i64),
            Value::Bool(!position.is_multiple_of(3)),
        ];
        let values = made
            .into_iter()
            .enumerate()
            .map(|(column, value)| self.edited.get(&(id, column)).cloned().unwrap_or(value))
            .collect();
        PageRow::Data { id, values }
    }

    fn answer(&mut self, request: SourceRequest) -> SourceReply {
        match request {
            SourceRequest::Fetch(fetch) => {
                let PageRequest::Range(range) = fetch.page else {
                    return SourceReply::Page(Err(SourceError::Unsupported("paging by key")));
                };
                let end = range.end.min(ROWS);
                let rows = (range.start.min(end)..end).map(|at| self.row(at)).collect();
                SourceReply::Page(Ok(Page {
                    rows,
                    count: Count::Exact(ROWS),
                    totals: Vec::new(),
                    tree: Vec::new(),
                }))
            }
            SourceRequest::Apply(edits) => SourceReply::Applied(self.apply(&edits)),
            // Its capabilities say it neither lists values nor finds.
            SourceRequest::Facet(_) => SourceReply::Facet(Err(SourceError::Unsupported("facets"))),
            SourceRequest::Find(_) => SourceReply::Found(Err(SourceError::Unsupported("find"))),
            // A request of a kind added later: refused with an error.
            _ => SourceReply::Page(Err(SourceError::Unsupported("this request"))),
        }
    }

    /// All or nothing: every edit is checked before one is made.
    fn apply(&mut self, edits: &[Edit]) -> Result<Vec<Change>, SourceError> {
        let mut cells = Vec::new();
        for edit in edits {
            let Edit::SetCell { row, column, value } = edit else {
                return Err(SourceError::Unsupported("adding, deleting and moving rows"));
            };
            let index = self.schema.iter().position(|spec| spec.id == *column);
            let index = index.ok_or(SourceError::UnknownColumn)?;
            if row.0 == 0 || row.0 > ROWS as u64 {
                return Err(SourceError::UnknownRow(*row));
            }
            if !self.schema[index].ty.accepts(value) {
                return Err(SourceError::WrongType(column.clone()));
            }
            cells.push((*row, index, column.clone(), value.clone()));
        }
        let mut changes = Vec::new();
        for (row, index, column, new) in cells {
            let PageRow::Data { values, .. } = self.row(row.0 as usize - 1) else { continue };
            let old = values[index].clone();
            self.edited.insert((row, index), new.clone());
            changes.push(Change::Cell { row, column, old, new });
        }
        Ok(changes)
    }
}

impl PagedSource for Remote {
    fn schema(&self) -> &[ColumnSpec] {
        &self.schema
    }

    fn capabilities(&self) -> Capabilities {
        // It keeps its own order: no filter, search or sort.
        Capabilities { edit: true, exact_count: true, ..Capabilities::default() }
    }

    fn start(&mut self, id: RequestId, request: SourceRequest) {
        self.waiting.push((self.clock.get() + LATENCY, id, request));
    }

    fn cancel(&mut self, id: RequestId) {
        // A fetch nobody waits for is dropped; an edit is still made.
        self.waiting.retain(|(_, waiting, request)| {
            *waiting != id || matches!(request, SourceRequest::Apply(_))
        });
    }

    fn poll(&mut self) -> Vec<(RequestId, SourceReply)> {
        let now = self.clock.get();
        let (due, waiting): (Vec<_>, Vec<_>) =
            std::mem::take(&mut self.waiting).into_iter().partition(|(due, ..)| *due <= now);
        self.waiting = waiting;
        due.into_iter().map(|(_, id, request)| (id, self.answer(request))).collect()
    }
}

struct Shell {
    grid: Entity<GridView>,
    _poll: Task<()>,
}

impl Render for Shell {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(self.grid.clone())
    }
}

fn main() {
    ui::application().with_assets(Assets).run(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
        cx.activate(true);
        let bounds = Bounds::centered(None, size(px(1000.), px(640.)), cx);
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            ..Default::default()
        };
        let opened = ui::open_window(options, cx, |window, cx| {
            let clock = Rc::new(Cell::new(0));
            let source = Remote::new(clock.clone());
            let state = cx.new(|cx| GridState::paged(Box::new(source), cx));
            let grid = cx.new(|cx| GridView::new(state.clone(), cx));
            let focus = grid.read(cx).focus_handle(cx);
            window.focus(&focus, cx);
            cx.new(|cx| {
                // The host's part: move the clock on and tell the grid
                // to take in what the source has. An app would do this
                // when a reply arrives instead of on a timer.
                let started = Instant::now();
                let state = state.downgrade();
                let poll = cx.spawn(async move |_, cx| {
                    loop {
                        cx.background_executor().timer(Duration::from_millis(16)).await;
                        let now = started.elapsed().as_millis() as u64;
                        clock.set(now);
                        let polled = state.update(cx, |state, cx| {
                            state.poll_source(now, cx);
                            state.tick(now, cx);
                        });
                        if polled.is_err() {
                            break;
                        }
                    }
                });
                Shell { grid, _poll: poll }
            })
        });
        if let Ok((window, _)) = opened {
            let _ = window.update(cx, |_, window, _| {
                window.activate_window();
                window.set_window_title("Isonomic Grid: ten million rows, paged");
            });
        }
    });
}

#[cfg(test)]
mod tests {
    use grid_core::ColumnId;
    use grid_query::{PagedConfig, PagedRows};

    use super::*;

    #[test]
    fn the_source_pages_ten_million_rows_and_takes_edits_whole() {
        let clock = Rc::new(Cell::new(0));
        let mut rows = PagedRows::new(Box::new(Remote::new(clock.clone())), PagedConfig::default());
        let wait = |rows: &mut PagedRows| {
            for _ in 0..8 {
                clock.set(clock.get() + LATENCY);
                rows.poll(clock.get());
            }
        };
        rows.show(0..40, 0);
        assert!(rows.row(0).is_none());
        wait(&mut rows);
        assert_eq!((rows.row_count(), rows.row_id(0)), (ROWS, Some(RowId(1))));
        // The far end, without anything between being held.
        rows.show(ROWS - 40..ROWS, clock.get());
        wait(&mut rows);
        assert_eq!(rows.row_id(ROWS - 1), Some(RowId(ROWS as u64)));
        assert!(rows.cached_rows() <= 1_000);
        // An edit shows at once and is kept when the rows come again.
        let id = RowId(ROWS as u64);
        let set = |value| Edit::SetCell { row: id, column: ColumnId::new("units"), value };
        rows.send(&[set(Value::Int(7))]).unwrap();
        wait(&mut rows);
        rows.reload();
        wait(&mut rows);
        assert_eq!(rows.value(ROWS - 1, 2), Some(&Value::Int(7)));
        // A batch with one bad edit changes nothing.
        let bad = Edit::DeleteRow { row: id };
        rows.send(&[set(Value::Int(8)), bad]).unwrap();
        wait(&mut rows);
        assert_eq!(rows.value(ROWS - 1, 2), Some(&Value::Int(7)));
    }
}
