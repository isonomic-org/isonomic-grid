// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Live widgets in cells, in headless windows: made for the cells that
//! need them now, never past the caps, and cut by pinned columns.

extern crate ui as gpui;

mod common;

use common::{click, open, settle};
use grid_core::ColumnId;
use grid_gpui::{GridView, LiveWhen, LiveWidget, MOST_LIVE_ELEMENTS, MOST_LIVE_VIEWS};
use ui::{
    AppContext as _, Context, Entity, IntoElement, Modifiers, Render, Styled as _, TestAppContext,
    VisualTestContext, Window, div, px, size,
};

struct Probe;

impl Render for Probe {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().size_full()
    }
}

fn element() -> LiveWidget {
    LiveWidget::element(|_, _, _| div().size_full().into_any_element())
}

fn live(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    column: &str,
    when: LiveWhen,
    widget: LiveWidget,
) {
    view.update(cx, |view, cx| view.set_live_cells(ColumnId::new(column), when, widget, cx));
    settle(cx);
}

fn counts(view: &Entity<GridView>, cx: &mut VisualTestContext) -> (usize, usize) {
    settle(cx);
    view.read_with(cx, |view, _| view.live_widget_counts())
}

fn hover(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize, column: usize) {
    let bounds = view.read_with(cx, |view, _| view.cell_bounds(row, column)).unwrap();
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::none());
    settle(cx);
}

#[ui::test]
fn hovering_a_live_cell_makes_one_widget_and_moving_away_takes_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 50);
    live(&view, cx, "team", LiveWhen::Active, element());
    assert_eq!(counts(&view, cx), (0, 0), "the active cell is not in a live column");
    hover(&view, cx, 3, 1);
    assert_eq!(counts(&view, cx), (1, 0));
    let widget = cx.debug_bounds("live-3-1").expect("the widget is over its cell");
    let cell = view.read_with(cx, |view, _| view.cell_bounds(3, 1)).unwrap();
    assert_eq!(widget, cell);
    hover(&view, cx, 3, 0);
    assert_eq!(counts(&view, cx), (0, 0));
    assert!(cx.debug_bounds("live-3-1").is_none());
}

#[ui::test]
fn the_active_live_cell_keeps_its_widget_while_others_are_hovered(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 50);
    live(&view, cx, "team", LiveWhen::Active, element());
    click(&view, cx, 2, 1, Modifiers::none());
    hover(&view, cx, 5, 1);
    assert_eq!(counts(&view, cx), (2, 0));
    hover(&view, cx, 5, 0);
    assert_eq!(counts(&view, cx), (1, 0));
    assert!(cx.debug_bounds("live-2-1").is_some());
}

#[ui::test]
fn always_live_columns_stop_at_the_caps(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 2_000);
    cx.simulate_resize(size(px(900.), px(6_000.)));
    settle(cx);
    for column in ["name", "team", "n"] {
        live(&view, cx, column, LiveWhen::Always, element());
    }
    let shown = view.read_with(cx, |view, _| view.visible_rows().len());
    assert!(shown * 3 > MOST_LIVE_ELEMENTS, "{shown} rows in view");
    assert_eq!(counts(&view, cx), (MOST_LIVE_ELEMENTS, 0));
    let probe = LiveWidget::view(|_, _, cx| Some(cx.new(|_| Probe).into()));
    for column in ["name", "team", "n"] {
        live(&view, cx, column, LiveWhen::Always, probe.clone());
    }
    assert_eq!(counts(&view, cx), (0, MOST_LIVE_VIEWS));
    // The first cells from the top left are the live ones.
    assert!(cx.debug_bounds("live-0-0").is_some());
    // Scrolling far keeps the count, and no view is kept past it.
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.scroll_to(0.0, 20_000.0, cx))
    });
    common::next_frames(cx);
    assert_eq!(counts(&view, cx), (0, MOST_LIVE_VIEWS));
    assert!(cx.debug_bounds("live-0-0").is_none());
}

#[ui::test]
fn a_view_that_cannot_be_made_leaves_the_cell_painted(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 50);
    live(&view, cx, "team", LiveWhen::Active, LiveWidget::view(|_, _, _| None));
    hover(&view, cx, 3, 1);
    assert_eq!(counts(&view, cx), (0, 0));
    assert!(cx.debug_bounds("live-3-1").is_none());
    let painted = view.read_with(cx, |view, _| view.painted_cells());
    assert!(painted > 0);
}

#[ui::test]
fn a_widget_scrolled_under_a_pinned_column_is_cut_by_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 50);
    cx.simulate_resize(size(px(200.), px(400.)));
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            (0..3).for_each(|at| state.set_width(at, 6.0, cx));
            state.pin_columns(1, 0, cx);
        })
    });
    settle(cx);
    live(&view, cx, "team", LiveWhen::Always, element());
    let pinned = view.read_with(cx, |view, _| view.cell_bounds(0, 0)).unwrap();
    let edge = pinned.origin.x + pinned.size.width;
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.scroll_to(40.0, 0.0, cx)));
    settle(cx);
    let cell = view.read_with(cx, |view, _| view.cell_bounds(0, 1)).unwrap();
    assert!(cell.origin.x < edge, "the cell runs under the pinned column");
    common::next_frames(cx);
    let widget = cx.debug_bounds("live-0-1").expect("a widget for the cell");
    assert!((widget.origin.x - edge).abs() < px(0.5), "{widget:?} starts at {edge:?}");
    assert!(
        (widget.origin.x + widget.size.width - (cell.origin.x + cell.size.width)).abs() < px(0.5)
    );
}
