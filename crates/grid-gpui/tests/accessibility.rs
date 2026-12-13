// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What the grid gives assistive technology, and the keys that reach
//! its menu, in headless windows.

extern crate ui as gpui;

mod common;

use common::{keys, open, open_table, settle, table};
use grid_core::*;
use grid_gpui::{AccessibleNode, AccessibleRole, GridView};
use grid_interact::Cell;
use ui::{Entity, Focusable as _, TestAppContext, VisualTestContext};

fn nodes(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<AccessibleNode> {
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    settle(cx);
    view.read_with(cx, |view, _| view.accessible_nodes())
}

fn find(nodes: &[AccessibleNode], row: Option<usize>, column: usize) -> &AccessibleNode {
    nodes.iter().find(|node| node.row == row && node.column == column).expect("a node there")
}

#[ui::test]
fn titles_and_cells_in_view_are_given_with_their_roles_and_text(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 50);
    assert!(view.read_with(cx, |view, _| view.accessible_nodes()).is_empty());
    let given = nodes(&view, cx);
    let title = find(&given, None, 0);
    assert_eq!((title.role, title.label.as_str()), (AccessibleRole::ColumnHeader, "Name"));
    assert_eq!(title.sorted, None);
    let cell = find(&given, Some(2), 0);
    assert_eq!(cell.role, AccessibleRole::Cell);
    assert_eq!((cell.label.as_str(), cell.value.as_str()), ("Name", "row 000002"));
    assert!(!cell.selected && !cell.active && !cell.read_only);
    let first = find(&given, Some(0), 0);
    assert!(first.active && first.selected);
    // Only what is in view: titles first, then rows in order.
    assert!(given.iter().all(|node| node.row.is_none_or(|row| row < 50)));
    assert_eq!(given[0].role, AccessibleRole::ColumnHeader);
    assert!(given.len() < 3 + 50 * 3);
}

#[ui::test]
fn moving_and_sorting_show_in_what_is_given(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 50);
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.sort_by(2, cx)));
    keys(cx, "secondary-home down shift-down");
    let given = nodes(&view, cx);
    assert_eq!(find(&given, None, 2).sorted, Some(Direction::Ascending));
    let active: Vec<_> = given.iter().filter(|node| node.active).collect();
    assert_eq!(active.len(), 1);
    let selected = given.iter().filter(|node| node.selected).count();
    assert_eq!(selected, 2);
}

#[ui::test]
fn a_group_row_says_whether_it_is_open(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.group_by(vec![ColumnId::new("team")], cx))
    });
    let given = nodes(&view, cx);
    let group = find(&given, Some(0), 0);
    assert_eq!(group.role, AccessibleRole::GroupRow);
    assert!(group.label.contains("apps"), "{}", group.label);
    assert_eq!(group.expanded, Some(true));
    // Closed by its row, it says so.
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.toggle_group(0, cx)));
    let given = nodes(&view, cx);
    assert_eq!(find(&given, Some(0), 0).expanded, Some(false));
}

#[ui::test]
fn read_only_cells_say_so(cx: &mut TestAppContext) {
    let mut locked = table(10);
    let specs: Vec<ColumnSpec> = locked.specs().to_vec();
    let mut read_only = Table::new(
        specs
            .into_iter()
            .map(|spec| if spec.id.as_str() == "n" { spec.read_only(true) } else { spec })
            .collect(),
    );
    for row in 0..locked.len() {
        let values: Vec<Value> = (0..3).map(|column| locked.get(row, column)).collect();
        read_only.push(&values).unwrap();
    }
    locked = read_only;
    let (view, cx) = open_table(cx, locked);
    let given = nodes(&view, cx);
    assert!(find(&given, Some(1), 2).read_only);
    assert!(!find(&given, Some(1), 0).read_only);
}

#[ui::test]
fn the_menu_opens_from_the_keyboard_and_acts_on_the_grid(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 20);
    keys(cx, "right right");
    keys(cx, "shift-f10");
    // The first entry sorts the active cell's column up.
    keys(cx, "down enter");
    let sorted = view.read_with(cx, |view, cx| view.state().read(cx).sorted(2));
    assert_eq!(sorted, Some(Direction::Ascending));
    // The keys go back to the grid; the active cell went with its row,
    // last now.
    keys(cx, "up");
    let active = view.read_with(cx, |view, cx| view.state().read(cx).selection().active);
    assert_eq!(active, Cell { row: 18, column: 2 });
}

#[ui::test]
fn the_active_group_row_is_drawn_with_focus(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.group_by(vec![ColumnId::new("team")], cx))
    });
    keys(cx, "secondary-home");
    settle(cx);
    let outline = view.read_with(cx, |view, _| view.focus_outline()).expect("an outline");
    let cell = view.read_with(cx, |view, _| view.cell_bounds(0, 1)).unwrap();
    // Across the row, not one cell.
    assert!(outline.size.width > cell.size.width, "{outline:?}");
}

#[ui::test]
fn an_entry_of_the_key_menu_that_opens_a_panel_keeps_the_keyboard_there(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 20);
    keys(cx, "right");
    keys(cx, "shift-f10");
    // Sort ascending, Sort descending, Add to sort, (Remove from sort
    // and Clear sort, off), Filter column.
    keys(cx, "down down down down enter");
    assert_eq!(view.read_with(cx, |view, _| view.filter_menu_column()), Some(1));
    // Escape is the filter menu's: it closes, and the grid has the keys.
    keys(cx, "escape");
    assert_eq!(view.read_with(cx, |view, _| view.filter_menu_column()), None);
    keys(cx, "down");
    let active = view.read_with(cx, |view, cx| view.state().read(cx).selection().active);
    assert_eq!(active, Cell { row: 1, column: 1 });
}

#[ui::test]
fn the_key_menu_opens_on_a_view_with_no_rows(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 20);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.set_search("nothing like it", cx))
    });
    let rows = view.update(cx, |view, cx| view.state().update(cx, |state, _| state.row_count()));
    assert_eq!(rows, 0);
    keys(cx, "shift-f10");
    // Escape closes it, and the grid has the keys again.
    keys(cx, "escape");
    keys(cx, "secondary-shift-f");
    assert!(view.read_with(cx, |view, _| view.find_label()).is_some());
}

// The host moving focus to the grid in code closes the menu.
#[ui::test]
fn the_key_menu_closes_when_the_host_moves_focus(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 20);
    // Focus events are told in an active window.
    cx.update(|window, _| window.activate_window());
    settle(cx);
    keys(cx, "shift-f10");
    settle(cx);
    assert!(view.read_with(cx, |view, _| view.is_key_menu_open()));
    // The host focuses the grid in its own code, with no click or key.
    cx.update(|window, cx| {
        let focus = view.read(cx).focus_handle(cx);
        window.focus(&focus, cx);
    });
    settle(cx);
    assert!(!view.read_with(cx, |view, _| view.is_key_menu_open()));
    keys(cx, "down");
    let active = view.read_with(cx, |view, cx| view.state().read(cx).selection().active);
    assert_eq!(active, Cell { row: 1, column: 0 });
}

#[ui::test]
fn the_key_menu_stays_while_the_window_is_away(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 20);
    cx.update(|window, _| window.activate_window());
    settle(cx);
    keys(cx, "shift-f10");
    settle(cx);
    cx.deactivate_window();
    settle(cx);
    cx.update(|window, _| window.activate_window());
    settle(cx);
    assert!(view.read_with(cx, |view, _| view.is_key_menu_open()));
    // Escape gives the keyboard back to the grid.
    keys(cx, "escape");
    keys(cx, "down");
    let active = view.read_with(cx, |view, cx| view.state().read(cx).selection().active);
    assert_eq!(active, Cell { row: 1, column: 0 });
}

/// Two grids side by side in one window.
struct Pair {
    left: ui::Entity<GridView>,
    right: ui::Entity<GridView>,
}

impl ui::Render for Pair {
    fn render(&mut self, _: &mut ui::Window, _: &mut ui::Context<Self>) -> impl ui::IntoElement {
        use ui::{ParentElement as _, Styled as _};
        ui::div().flex().size_full().child(self.left.clone()).child(self.right.clone())
    }
}

#[ui::test]
fn each_grid_in_a_window_has_its_own_menu(cx: &mut TestAppContext) {
    use ui::AppContext as _;
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let (pair, cx) = cx.add_window_view(|window, cx| {
        let grid = |cx: &mut ui::Context<Pair>| {
            let state = cx.new(|cx| grid_gpui::GridState::new(table(20), cx));
            cx.new(|cx| GridView::new(state, cx))
        };
        let (left, right) = (grid(cx), grid(cx));
        window.focus(&left.focus_handle(cx), cx);
        Pair { left, right }
    });
    cx.update(|window, _| window.activate_window());
    settle(cx);
    let (left, right) = pair.read_with(cx, |pair, _| (pair.left.clone(), pair.right.clone()));
    let open = |view: &ui::Entity<GridView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| view.is_key_menu_open())
    };
    keys(cx, "shift-f10");
    assert!(open(&left, cx) && !open(&right, cx));
    // The other grid takes focus in code and opens its own menu; the
    // first one's closes.
    cx.update(|window, cx| window.focus(&right.read(cx).focus_handle(cx), cx));
    settle(cx);
    keys(cx, "shift-f10");
    assert!(!open(&left, cx) && open(&right, cx));
}
