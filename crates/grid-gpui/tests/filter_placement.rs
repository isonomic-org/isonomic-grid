// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The filter menu and the filter builder stay inside narrow, short and
//! tiny windows, and what they hold can be scrolled to.

extern crate ui as gpui;

mod common;

use common::{click, keys, next_frames, open, settle};
use grid_gpui::{BuildFilter, GridView};
use ui::{
    Bounds, Entity, Modifiers, Pixels, Point, ScrollDelta, ScrollEvent, TestAppContext,
    VisualTestContext, point, px, size,
};

fn inside(inner: Bounds<Pixels>, outer: Bounds<Pixels>) -> bool {
    inner.top() >= outer.top()
        && inner.left() >= outer.left()
        && inner.bottom() <= outer.bottom()
        && inner.right() <= outer.right()
}

fn screen(cx: &mut VisualTestContext) -> Bounds<Pixels> {
    cx.update(|window, _| Bounds::new(point(px(0.), px(0.)), window.viewport_size()))
}

fn bounds(cx: &mut VisualTestContext, selector: &'static str) -> Bounds<Pixels> {
    cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is not drawn"))
}

/// Scrolls as far down as the wheel goes at a point, kept on screen.
fn scroll_down(cx: &mut VisualTestContext, at: Point<Pixels>) {
    let screen = screen(cx);
    let at = point(
        at.x.clamp(screen.left(), screen.right() - px(1.)),
        at.y.clamp(screen.top(), screen.bottom() - px(1.)),
    );
    cx.simulate_event(ScrollEvent {
        position: at,
        delta: ScrollDelta::Pixels(point(px(0.), px(-4000.))),
        ..Default::default()
    });
    next_frames(cx);
}

/// Opens the filter menu of the last column, from its first cell.
fn open_last_menu(view: &Entity<GridView>, cx: &mut VisualTestContext) {
    click(view, cx, 0, 2, Modifiers::default());
    keys(cx, "alt-down");
    next_frames(cx);
    assert_eq!(view.read_with(cx, |view, _| view.filter_menu_column()), Some(2));
}

#[ui::test]
fn the_menu_of_the_rightmost_column_stays_inside_a_narrow_window(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30);
    // A window that ends a little past the middle of the last header.
    let centre = view.read_with(cx, |view, _| view.header_point(2)).unwrap();
    cx.simulate_resize(size(centre.x + px(40.), px(600.)));
    settle(cx);
    open_last_menu(&view, cx);
    let screen = screen(cx);
    // The search field spans the menu, and Apply sits in its bottom
    // right corner.
    let needle = bounds(cx, "filter-needle");
    assert!(inside(needle, screen), "the search field {needle:?} is inside {screen:?}");
    let apply = bounds(cx, "filter-apply");
    assert!(inside(apply, screen), "Apply {apply:?} is inside {screen:?}");
    let menu = bounds(cx, "filter-menu");
    assert!(inside(menu, screen), "the menu {menu:?} is inside {screen:?}");
}

#[ui::test]
fn the_menu_stays_inside_a_short_window_and_scrolls_to_its_last_value(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30);
    cx.simulate_resize(size(px(480.), px(240.)));
    settle(cx);
    open_last_menu(&view, cx);
    let screen = screen(cx);
    // The field that has the keyboard focus shows as the menu opens.
    let needle = bounds(cx, "filter-needle");
    assert!(inside(needle, screen), "the focused field {needle:?} is inside {screen:?}");

    // The menu, then its checklist, scroll as far as they go: the last
    // of the thirty values then shows inside both, and in the window.
    scroll_down(cx, needle.center());
    let list = bounds(cx, "filter-values");
    scroll_down(cx, list.center());
    let list = bounds(cx, "filter-values");
    let last = bounds(cx, "filter-value-29");
    assert!(inside(last, screen), "the last value {last:?} is inside {screen:?}");
    assert!(inside(last, list), "the last value {last:?} shows in the checklist {list:?}");
    let menu = bounds(cx, "filter-menu");
    assert!(inside(menu, screen), "the menu {menu:?} is inside {screen:?}");
    assert!(inside(list, menu), "the checklist {list:?} shows in the menu {menu:?}");
    let apply = bounds(cx, "filter-apply");
    assert!(inside(apply, menu), "Apply {apply:?} is reached in {menu:?}");
}

#[ui::test]
fn the_keyboard_focus_is_scrolled_into_view(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30);
    // Short enough that the menu scrolls as well as its checklist.
    cx.simulate_resize(size(px(480.), px(220.)));
    settle(cx);
    open_last_menu(&view, cx);
    // Scrolled to the end, the menu hides "Select all" and the checklist
    // hides its first value.
    let needle = bounds(cx, "filter-needle");
    scroll_down(cx, needle.center());
    let list = bounds(cx, "filter-values");
    scroll_down(cx, list.center());
    let menu = bounds(cx, "filter-menu");
    // However short the window, the checklist keeps four whole rows.
    let (first, second) = (bounds(cx, "filter-value-0"), bounds(cx, "filter-value-1"));
    let four = (second.top() - first.top()) * 3. + first.size.height;
    assert!(list.size.height >= four, "the checklist {list:?} holds four rows of {first:?}");
    assert!(!inside(bounds(cx, "filter-needle"), menu), "scrolled, the search field is hidden");
    let list = bounds(cx, "filter-values");
    assert!(!inside(bounds(cx, "filter-value-0"), list), "scrolled, the first value is hidden");

    // The focus moving to each brings it back: on from the search field
    // past "Select all" to the first value, then back.
    let step = |cx: &mut VisualTestContext, back: bool| {
        cx.update(|window, cx| if back { window.focus_prev(cx) } else { window.focus_next(cx) });
        next_frames(cx);
    };
    step(cx, false);
    step(cx, false);
    let first = bounds(cx, "filter-value-0");
    let list = bounds(cx, "filter-values");
    assert!(inside(first, list), "the first value {first:?} shows in {list:?} with the focus");
    assert!(inside(list, bounds(cx, "filter-menu")), "and the checklist shows in the menu");
    step(cx, true);
    step(cx, true);
    let needle = bounds(cx, "filter-needle");
    let menu = bounds(cx, "filter-menu");
    assert!(inside(needle, menu), "the search field {needle:?} shows in {menu:?} with the focus");
}

#[ui::test]
fn the_builder_stays_inside_narrow_and_short_windows(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30);
    cx.simulate_resize(size(px(320.), px(200.)));
    settle(cx);
    cx.dispatch_action(BuildFilter);
    next_frames(cx);
    assert!(view.read_with(cx, |view, _| view.builder_open()));
    for _ in 0..6 {
        // The button to add one is past those added, so the conditions
        // are scrolled to it first.
        if let Some(tree) = cx.debug_bounds("builder-tree") {
            scroll_down(cx, tree.center());
        }
        let add = bounds(cx, "builder-add-root");
        cx.simulate_click(add.center(), Modifiers::default());
        next_frames(cx);
    }
    let screen = screen(cx);
    // Apply sits in the bottom right corner, below the conditions.
    let apply = bounds(cx, "builder-apply");
    assert!(inside(apply, screen), "Apply {apply:?} is inside {screen:?}");
    let builder = bounds(cx, "builder");
    assert!(inside(builder, screen), "the builder {builder:?} is inside {screen:?}");
    assert!(inside(apply, builder), "Apply {apply:?} shows in {builder:?}");

    // Its conditions scroll to the last one.
    let tree = bounds(cx, "builder-tree");
    scroll_down(cx, tree.center());
    let tree = bounds(cx, "builder-tree");
    let last = bounds(cx, "builder-remove-5");
    assert!(inside(last, tree), "the last condition {last:?} shows in {tree:?}");
    assert!(inside(last, screen), "the last condition {last:?} is inside {screen:?}");
}

#[ui::test]
fn tiny_windows_leave_the_menu_and_builder_open(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30);
    open_last_menu(&view, cx);
    for (width, height) in [(40., 40.), (1., 1.), (0., 0.), (300., 0.), (0., 300.)] {
        cx.simulate_resize(size(px(width), px(height)));
        next_frames(cx);
        assert_eq!(view.read_with(cx, |view, _| view.filter_menu_column()), Some(2));
    }
    cx.simulate_resize(size(px(480.), px(240.)));
    next_frames(cx);
    keys(cx, "escape");
    cx.dispatch_action(BuildFilter);
    for (width, height) in [(40., 40.), (0., 0.)] {
        cx.simulate_resize(size(px(width), px(height)));
        next_frames(cx);
        assert!(view.read_with(cx, |view, _| view.builder_open()));
    }
}

#[ui::test]
fn the_builder_scrolls_the_keyboard_focus_into_view(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30);
    cx.simulate_resize(size(px(480.), px(240.)));
    settle(cx);
    cx.dispatch_action(BuildFilter);
    next_frames(cx);
    assert!(view.read_with(cx, |view, _| view.builder_open()));
    for _ in 0..6 {
        if let Some(tree) = cx.debug_bounds("builder-tree") {
            scroll_down(cx, tree.center());
        }
        let add = bounds(cx, "builder-add-root");
        cx.simulate_click(add.center(), Modifiers::default());
        next_frames(cx);
    }
    let shows = |cx: &mut VisualTestContext, selector: &'static str| {
        let tree = bounds(cx, "builder-tree");
        cx.debug_bounds(selector).is_some_and(|part| inside(part, tree))
    };
    // Scrolled to the end, the conditions hide the group's heading.
    let tree = bounds(cx, "builder-tree");
    scroll_down(cx, tree.center());
    assert!(!shows(cx, "builder-join-root"), "scrolled, the heading is hidden");
    assert!(shows(cx, "builder-first-5"));
    let step = |cx: &mut VisualTestContext| {
        cx.update(|window, cx| window.focus_next(cx));
        next_frames(cx);
    };
    // The focus moving to the heading's switch brings it back.
    step(cx);
    assert!(shows(cx, "builder-join-root"), "the heading shows with the focus");
    assert!(!shows(cx, "builder-first-5"), "and the last condition is scrolled away");
    // On through the conditions, the last one comes back into view.
    let mut steps = 0;
    while !shows(cx, "builder-first-5") {
        steps += 1;
        assert!(steps <= 30, "the last condition never shows");
        step(cx);
    }
    assert!(inside(bounds(cx, "builder-tree"), bounds(cx, "builder")));
}
