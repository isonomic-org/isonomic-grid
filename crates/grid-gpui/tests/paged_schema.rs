// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A paged source whose columns are past the column limit: they are
//! refused, not cut, and the grid says why.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::settle;
use grid_core::*;
use grid_gpui::{GridEvent, GridState, GridView};
use ui::{AppContext as _, TestAppContext};

/// A source of the given columns that never answers.
struct Wide(Vec<ColumnSpec>);

impl PagedSource for Wide {
    fn schema(&self) -> &[ColumnSpec] {
        &self.0
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities::default()
    }

    fn start(&mut self, _: RequestId, _: SourceRequest) {}

    fn poll(&mut self) -> Vec<(RequestId, SourceReply)> {
        Vec::new()
    }
}

fn wide(columns: usize) -> Wide {
    let spec = |at: usize| ColumnSpec::new(&format!("c{at}"), "", ColumnType::Text);
    Wide((0..columns).map(spec).collect())
}

/// The columns shown and what the first two polls refused.
fn open(cx: &mut TestAppContext, source: Wide) -> (usize, Vec<String>) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let (view, cx) = cx.add_window_view(move |_, cx| {
        let state = cx.new(|cx| GridState::paged(Box::new(source), cx));
        GridView::new(state, cx)
    });
    settle(cx);
    let state = view.read_with(cx, |view, _| view.state().clone());
    let seen = Rc::new(RefCell::new(Vec::new()));
    let events = seen.clone();
    cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &GridEvent, _| {
            if let GridEvent::Refused(why) = event {
                events.borrow_mut().push(why.clone());
            }
        })
        .detach()
    });
    for now in [1, 2] {
        state.update(cx, |state, cx| state.poll_source(now, cx));
        settle(cx);
    }
    let shown = state.read_with(cx, |state, _| state.column_count());
    let refused = seen.borrow().clone();
    (shown, refused)
}

#[ui::test]
fn columns_past_the_limit_are_refused_and_said_once(cx: &mut TestAppContext) {
    let (shown, refused) = open(cx, wide(Limits::default().columns + 1));
    assert_eq!(shown, 0, "no column is shown, rather than some cut off");
    assert_eq!(refused, ["could not show the columns: limit exceeded: columns"]);
}

#[ui::test]
fn columns_at_the_limit_are_all_shown(cx: &mut TestAppContext) {
    let (shown, refused) = open(cx, wide(Limits::default().columns));
    assert_eq!(shown, Limits::default().columns);
    assert!(refused.is_empty(), "{refused:?}");
}
