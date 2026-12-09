// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Columns in a headless window: order, visibility, pins and fitting,
//! and the menu a secondary click opens.

extern crate ui as gpui;

mod common;

use common::{active, click, keys, next_frames, open, settle, text};
use grid_core::{ColumnId, Direction};
use grid_gpui::{
    ClearSort, FitColumn, GridView, HideColumn, PinThroughColumn, ShowAllColumns, SortAscending,
    SortDescending, UnpinColumns,
};
use grid_interact::Cell;
use ui::test::{TestQueryExt as _, TestWindowExt as _};
use ui::{
    Action, Bounds, Entity, Focusable as _, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent,
    MouseUpEvent, Pixels, Point, Role, ScrollDelta, ScrollEvent, TestAppContext, VisualTestContext,
    point, px, size,
};

fn shown(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<String> {
    view.read_with(cx, |view, cx| {
        let columns = view.state().read(cx).shown_columns();
        columns.iter().map(|id| id.as_str().to_owned()).collect()
    })
}

#[ui::test]
fn columns_move_hide_and_show_and_the_selection_goes_with_them(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 20);
    click(&view, cx, 2, 1, Modifiers::none());
    assert_eq!(text(&view, cx, 2, 1), "infra");

    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.move_column(1, 2, cx)));
    settle(cx);
    assert_eq!(shown(&view, cx), ["name", "n", "team"]);
    assert_eq!(active(&view, cx), Cell { row: 2, column: 2 }, "still on the team column");
    assert_eq!(text(&view, cx, 2, 2), "infra");

    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.hide_column(0, cx)));
    settle(cx);
    assert_eq!(shown(&view, cx), ["n", "team"]);
    assert_eq!(active(&view, cx), Cell { row: 2, column: 1 });
    let painted = view.read_with(cx, |view, _| view.painted_cells());
    let rows = view.read_with(cx, |view, _| view.visible_rows()).len();
    assert_eq!(painted, (rows + 1) * 2, "two columns are painted, not three");

    // The last column cannot be hidden; a column that is not there is ignored.
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.hide_column(0, cx);
            state.hide_column(0, cx);
            state.hide_column(7, cx);
            state.move_column(0, 9, cx);
            state.show_column(&ColumnId::new("nope"), 0, cx);
        })
    });
    settle(cx);
    assert_eq!(shown(&view, cx), ["team"]);
    assert_eq!(active(&view, cx), Cell { row: 2, column: 0 });

    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.show_column(&ColumnId::new("name"), 0, cx);
            state.show_column(&ColumnId::new("name"), 1, cx);
        })
    });
    settle(cx);
    assert_eq!(shown(&view, cx), ["name", "team"]);
    assert_eq!(text(&view, cx, 2, 0), "row 000002");
}

#[ui::test]
fn a_header_drag_moves_the_column_and_a_click_still_sorts(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 20);
    let header = |view: &Entity<GridView>, cx: &mut VisualTestContext, column: usize| {
        view.read_with(cx, |view, _| view.header_point(column)).unwrap()
    };
    let sorted = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |view, cx| view.state().read(cx).query().sort.len())
    };
    let left = MouseButton::Left;
    let from = header(&view, cx, 0);
    let to = header(&view, cx, 2);
    cx.simulate_event(MouseDownEvent {
        position: from,
        button: left,
        click_count: 1,
        ..Default::default()
    });
    let over = header(&view, cx, 1);
    cx.simulate_event(MouseMoveEvent {
        position: over,
        pressed_button: Some(left),
        ..Default::default()
    });
    settle(cx);
    assert_eq!(shown(&view, cx), ["team", "name", "n"], "it moves as the pointer does");
    cx.simulate_event(MouseMoveEvent {
        position: to,
        pressed_button: Some(left),
        ..Default::default()
    });
    cx.simulate_event(MouseUpEvent { position: to, button: left, ..Default::default() });
    settle(cx);
    assert_eq!(shown(&view, cx), ["team", "n", "name"]);
    assert_eq!(sorted(&view, cx), 0, "a drag does not sort");

    let second = header(&view, cx, 1);
    cx.simulate_click(second, Modifiers::none());
    settle(cx);
    assert_eq!(sorted(&view, cx), 1, "a click does");
    assert_eq!(shown(&view, cx), ["team", "n", "name"]);
}

#[ui::test]
fn pinned_columns_and_rows_stay_while_the_rest_scrolls(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 500);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            // Wider than the window, so there is something to scroll across.
            for column in 0..3 {
                state.set_width(column, 60.0, cx);
            }
            state.pin_columns(1, 0, cx);
            state.pin_rows(1, 1, cx);
        })
    });
    settle(cx);
    let at = |view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize, column: usize| {
        view.read_with(cx, |view, _| view.cell_bounds(row, column)).unwrap().origin
    };
    let window = cx.update(|window, _| window.viewport_size());
    let (pinned, first, second) = (at(&view, cx, 0, 0), at(&view, cx, 5, 0), at(&view, cx, 5, 1));
    let last = at(&view, cx, 499, 0);
    assert!(last.y < window.height, "the last row is pinned at the bottom");

    cx.simulate_event(ScrollEvent {
        position: point(px(300.), px(300.)),
        delta: ScrollDelta::Pixels(point(px(-200.), px(-90.))),
        ..Default::default()
    });
    settle(cx);
    assert_eq!(at(&view, cx, 0, 0), pinned, "the pinned corner does not move");
    assert_eq!(at(&view, cx, 499, 0), last);
    assert_eq!(at(&view, cx, 5, 0), first - point(px(0.), px(90.)), "a pinned column scrolls down");
    assert_eq!(
        at(&view, cx, 5, 1),
        second - point(px(200.), px(90.)),
        "the rest scrolls both ways"
    );
    assert_eq!(
        at(&view, cx, 0, 1),
        point(second.x - px(200.), pinned.y),
        "a pinned row scrolls across"
    );

    // A click lands on what is drawn there: the pinned row, not the row scrolled under it.
    cx.simulate_click(pinned + point(px(4.), px(4.)), Modifiers::none());
    settle(cx);
    assert_eq!(active(&view, cx), Cell { row: 0, column: 0 });

    // More pins than there is anything to pin are cut down, not trusted.
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.pin_columns(99, 99, cx);
            state.pin_rows(usize::MAX, usize::MAX, cx);
        })
    });
    settle(cx);
    let (columns, rows) = view.read_with(cx, |view, cx| view.state().read(cx).pins());
    assert_eq!((columns.leading, columns.trailing, rows.leading, rows.trailing), (3, 0, 500, 0));
}

#[ui::test]
fn a_double_click_on_an_edge_fits_the_column(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 20);
    let width = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |view, cx| view.state().read(cx).widths()[0])
    };
    let before = width(&view, cx);
    let press = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        let edge = view.read_with(cx, |view, _| view.header_edge(0)).unwrap();
        for click_count in 1..=2 {
            cx.simulate_event(MouseDownEvent {
                position: edge,
                button: MouseButton::Left,
                click_count,
                ..Default::default()
            });
            cx.simulate_event(MouseUpEvent {
                position: edge,
                button: MouseButton::Left,
                click_count,
                ..Default::default()
            });
        }
        settle(cx);
    };
    press(&view, cx);
    let fitted = width(&view, cx);
    assert!(fitted < before && fitted > 3.0, "narrower, to fit ten characters: {fitted}");

    // Longer text in view makes the fit wider.
    view.update(cx, |view, cx| {
        let long = "a much longer name than any of the others in this column";
        view.state().update(cx, |state, cx| state.set_cell_text(3, 0, long, cx).unwrap());
    });
    settle(cx);
    press(&view, cx);
    assert!(width(&view, cx) > before, "wider than it started: {}", width(&view, cx));
}

#[ui::test]
fn the_menu_acts_on_the_column_under_the_pointer(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30);
    let state = view.read_with(cx, |view, _| view.state().clone());
    let act = |cx: &mut VisualTestContext, action: Box<dyn Action>| {
        cx.update(|window, cx| {
            let focus = view.read(cx).focus_handle(cx);
            window.focus(&focus, cx);
            window.dispatch_action(action, cx);
        });
        settle(cx);
    };

    // A secondary press on a title opens the menu for that column.
    let title = view.read_with(cx, |view, _| view.header_point(2)).unwrap();
    cx.simulate_event(MouseDownEvent {
        position: title,
        button: MouseButton::Right,
        click_count: 1,
        ..Default::default()
    });
    cx.simulate_event(MouseUpEvent {
        position: title,
        button: MouseButton::Right,
        ..Default::default()
    });
    settle(cx);
    keys(cx, "escape");

    act(cx, Box::new(SortDescending));
    assert_eq!(state.read_with(cx, |state, _| state.sorted(2)), Some(Direction::Descending));
    assert_eq!(text(&view, cx, 0, 2), "30");
    act(cx, Box::new(SortAscending));
    assert_eq!(text(&view, cx, 0, 2), "1");
    act(cx, Box::new(ClearSort));
    assert_eq!(state.read_with(cx, |state, _| state.sorted(2)), None);
    assert_eq!(text(&view, cx, 0, 0), "row 000000");

    act(cx, Box::new(PinThroughColumn));
    assert_eq!(state.read_with(cx, |state, _| state.pins().0.leading), 3);
    act(cx, Box::new(UnpinColumns));
    assert_eq!(state.read_with(cx, |state, _| state.pins().0.leading), 0);

    let before = state.read_with(cx, |state, _| state.widths()[2]);
    act(cx, Box::new(FitColumn));
    assert_ne!(state.read_with(cx, |state, _| state.widths()[2]), before);

    act(cx, Box::new(HideColumn));
    assert_eq!(state.read_with(cx, |state, _| state.column_count()), 2);
    assert_eq!(state.read_with(cx, |state, _| state.hidden_columns().len()), 1);
    act(cx, Box::new(ShowAllColumns));
    assert_eq!(state.read_with(cx, |state, _| state.column_count()), 3);
    assert_eq!(text(&view, cx, 0, 2), "30");

    // A secondary press on a cell outside the selection moves it there,
    // and one inside the selection leaves it be.
    let at = |view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize, column: usize| {
        let bounds = view.read_with(cx, |view, _| view.cell_bounds(row, column)).unwrap();
        bounds.origin + point(px(4.), px(4.))
    };
    let position = at(&view, cx, 3, 1);
    cx.simulate_event(MouseDownEvent {
        position,
        button: MouseButton::Right,
        click_count: 1,
        ..Default::default()
    });
    settle(cx);
    keys(cx, "escape");
    assert_eq!(active(&view, cx), Cell { row: 3, column: 1 });
}

/// The bounds of the open menu, its first entry and its last.
fn menu_bounds(cx: &mut VisualTestContext) -> [Bounds<Pixels>; 3] {
    cx.update(|window, _| {
        let menu = window.try_find("popup-menu").expect("the menu is open");
        // Entries come in order from the top.
        let items = window.find_all_by_role(Role::MenuItem);
        let first = items.first().expect("the menu has entries").bounds();
        [menu.bounds(), first, items.last().expect("the menu has entries").bounds()]
    })
}

fn inside(inner: Bounds<Pixels>, outer: Bounds<Pixels>) -> bool {
    inner.top() >= outer.top()
        && inner.left() >= outer.left()
        && inner.bottom() <= outer.bottom()
        && inner.right() <= outer.right()
}

/// Opens the menu with a secondary click, and delivers the frames it
/// asks for as it opens.
fn open_menu(cx: &mut VisualTestContext, position: Point<Pixels>) {
    cx.simulate_event(MouseDownEvent {
        position,
        button: MouseButton::Right,
        click_count: 1,
        ..Default::default()
    });
    cx.simulate_event(MouseUpEvent { position, button: MouseButton::Right, ..Default::default() });
    settle(cx);
    next_frames(cx);
}

#[ui::test]
fn the_menu_stays_inside_a_short_window(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30);
    cx.simulate_resize(size(px(480.), px(240.)));
    settle(cx);
    let screen = cx.update(|window, _| Bounds::new(point(px(0.), px(0.)), window.viewport_size()));
    let title = view.read_with(cx, |view, _| view.header_point(2)).unwrap();
    // The lowest whole cell of the last column, where the menu cannot
    // open downward.
    let corner = view.read_with(cx, |view, _| {
        let grid = view.bounds();
        (0..30).rev().find_map(|row| view.cell_bounds(row, 2).filter(|b| inside(*b, grid)))
    });
    let corner = corner.expect("a cell of the last column is on screen");
    for position in [title, corner.center()] {
        open_menu(cx, position);
        let [menu, first, _] = menu_bounds(cx);
        assert!(inside(menu, screen), "the menu {menu:?} is inside the window {screen:?}");
        assert!(inside(first, menu), "the first entry {first:?} shows in {menu:?}");

        // The menu scrolls to its last entry, which then lies inside it.
        cx.simulate_event(ScrollEvent {
            position: menu.center(),
            delta: ScrollDelta::Pixels(point(px(0.), px(-2000.))),
            ..Default::default()
        });
        settle(cx);
        let [menu, _, last] = menu_bounds(cx);
        assert!(inside(last, menu), "the last entry {last:?} can be reached in {menu:?}");
        keys(cx, "escape");
        settle(cx);
    }
}

/// The bounds of the menu entry with a label, and whether it is checked.
fn entry(cx: &mut VisualTestContext, label: &str) -> (Bounds<Pixels>, Option<bool>) {
    cx.update(|window, _| {
        let entry = window.find_by_label(label);
        (entry.bounds(), entry.checked())
    })
}

/// A scrolling menu opens with its checked entry at the top (see
/// `docs/requests.md`, G5): on a column sorted descending in a short
/// window, "Sort descending" shows, checked, and the menu scrolls back
/// to "Sort ascending".
#[ui::test]
fn a_short_menu_on_a_sorted_column_opens_at_the_checked_entry(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30);
    let state = view.read_with(cx, |view, _| view.state().clone());
    state.update(cx, |state, cx| state.sort(2, Some(Direction::Descending), cx));
    cx.simulate_resize(size(px(480.), px(240.)));
    settle(cx);
    let title = view.read_with(cx, |view, _| view.header_point(2)).unwrap();
    open_menu(cx, title);
    let [menu, _, _] = menu_bounds(cx);
    let (descending, checked) = entry(cx, "Sort descending");
    assert!(inside(descending, menu), "the checked entry {descending:?} shows in {menu:?}");
    assert_eq!(checked, Some(true), "assistive technology hears the sort");
    assert_eq!(entry(cx, "Sort ascending").1, Some(false));

    cx.simulate_event(ScrollEvent {
        position: menu.center(),
        delta: ScrollDelta::Pixels(point(px(0.), px(2000.))),
        ..Default::default()
    });
    settle(cx);
    let [menu, _, _] = menu_bounds(cx);
    let (ascending, _) = entry(cx, "Sort ascending");
    assert!(inside(ascending, menu), "\"Sort ascending\" {ascending:?} is reached in {menu:?}");
}

#[ui::test]
fn a_titles_point_is_on_its_column_with_rows_or_none(cx: &mut TestAppContext) {
    for rows in [0, 5] {
        let (view, cx) = open(cx, rows);
        let point = |column, cx: &mut VisualTestContext| {
            view.read_with(cx, |view, _| view.header_point(column)).unwrap()
        };
        let (first, second) = (point(0, cx), point(1, cx));
        assert!(second.x > first.x, "{rows} rows: {first:?} {second:?}");
        // A press there sorts that column.
        cx.simulate_click(second, ui::Modifiers::none());
        settle(cx);
        let sorted = view.read_with(cx, |view, cx| view.state().read(cx).query().sort.clone());
        assert_eq!(
            sorted.first().map(|key| key.column.clone()),
            Some(ColumnId::new("team")),
            "{rows} rows"
        );
    }
}
