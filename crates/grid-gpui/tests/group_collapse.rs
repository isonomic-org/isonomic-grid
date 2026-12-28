// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Column groups that open and close, in headless windows: closed, a
//! group shows its summary columns; open, its detail columns.

extern crate ui as gpui;

mod common;

use common::{active, keys, open_table, settle};
use grid_core::*;
use grid_gpui::{AccessibleRole, ColumnGroup, GridState, GridView};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

fn ids(names: &[&str]) -> Vec<ColumnId> {
    names.iter().map(|id| ColumnId::new(id)).collect()
}

/// Name, then Q1's months and total, then Q2's.
fn quarters(rows: usize) -> Table {
    let names = ["name", "jan", "feb", "mar", "q1", "apr", "may", "jun", "q2"];
    let mut table = Table::new(
        names
            .iter()
            .enumerate()
            .map(|(at, id)| {
                let kind = if at == 0 { ColumnType::Text } else { ColumnType::Int };
                ColumnSpec::new(id, &id.to_uppercase(), kind)
            })
            .collect(),
    );
    for row in 0..rows {
        let mut values = vec![Value::text(&format!("r{row}"))];
        values.extend((1..names.len()).map(|at| Value::Int((row * 10 + at) as i64)));
        table.push(&values).unwrap();
    }
    table
}

fn groups() -> Vec<Vec<ColumnGroup>> {
    let q1 = ColumnGroup::new("Q1", ids(&["jan", "feb", "mar", "q1"]))
        .collapsible(ids(&["jan", "feb", "mar"]), ids(&["q1"]));
    let q2 = ColumnGroup::new("Q2", ids(&["apr", "may", "jun", "q2"]))
        .collapsible(ids(&["apr", "may", "jun"]), ids(&["q2"]));
    vec![vec![q1, q2]]
}

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    settle(cx);
    out
}

fn shown(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<String> {
    let columns = view.read_with(cx, |view, cx| view.state().read(cx).shown_columns());
    columns.iter().map(|id| id.as_str().to_owned()).collect()
}

fn grouped(cx: &mut TestAppContext) -> (Entity<GridView>, &mut VisualTestContext) {
    let (view, cx) = open_table(cx, quarters(20));
    with(&view, cx, |state, cx| state.set_column_groups(groups(), cx));
    (view, cx)
}

#[ui::test]
fn an_open_group_shows_its_detail_columns_and_not_its_total(cx: &mut TestAppContext) {
    let (view, cx) = grouped(cx);
    assert_eq!(shown(&view, cx), ["name", "jan", "feb", "mar", "apr", "may", "jun"]);
    let open = with(&view, cx, |state, _| state.column_group_open("Q1"));
    assert_eq!(open, Some(true));
    // The total is a group's, not a column the user hid.
    let hidden = view.read_with(cx, |view, cx| view.state().read(cx).hidden_columns());
    assert!(hidden.is_empty(), "{hidden:?}");
}

#[ui::test]
fn closing_q1_hides_its_detail_columns_and_shows_its_total(cx: &mut TestAppContext) {
    let (view, cx) = grouped(cx);
    with(&view, cx, |state, cx| state.set_column_group_open("Q1", false, cx));
    assert_eq!(shown(&view, cx), ["name", "q1", "apr", "may", "jun"]);
    assert_eq!(with(&view, cx, |state, _| state.closed_column_groups()), ["Q1"]);
    // The total's cells are drawn where January's were.
    let total = with(&view, cx, |state, _| state.cell_text(0, 1));
    assert_eq!(total, "4");
}

#[ui::test]
fn opening_it_again_restores_them_in_order_at_their_widths(cx: &mut TestAppContext) {
    let (view, cx) = grouped(cx);
    with(&view, cx, |state, cx| state.set_width(2, 12.0, cx));
    with(&view, cx, |state, cx| state.toggle_column_group("Q1", cx));
    with(&view, cx, |state, cx| state.toggle_column_group("Q1", cx));
    assert_eq!(shown(&view, cx), ["name", "jan", "feb", "mar", "apr", "may", "jun"]);
    let width = with(&view, cx, |state, _| state.widths()[2]);
    assert_eq!(width, 12.0);
}

#[ui::test]
fn the_active_cell_on_a_hidden_month_moves_to_the_total(cx: &mut TestAppContext) {
    let (view, cx) = grouped(cx);
    common::click(&view, cx, 3, 2, Modifiers::none());
    with(&view, cx, |state, cx| state.set_column_group_open("Q1", false, cx));
    let at = active(&view, cx);
    assert_eq!((at.row, at.column), (3, 1));
    let id = with(&view, cx, |state, _| state.shown_columns()[at.column].clone());
    assert_eq!(id.as_str(), "q1");
}

#[ui::test]
fn the_keys_close_and_open_the_group_of_the_active_column(cx: &mut TestAppContext) {
    let (view, cx) = grouped(cx);
    common::click(&view, cx, 0, 5, Modifiers::none());
    keys(cx, "alt-shift-left");
    assert_eq!(shown(&view, cx), ["name", "jan", "feb", "mar", "q2"]);
    keys(cx, "alt-shift-right");
    assert_eq!(shown(&view, cx), ["name", "jan", "feb", "mar", "apr", "may", "jun"]);
}

#[ui::test]
fn a_group_with_nothing_to_show_closed_keeps_its_first_column(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, quarters(5));
    let all = ColumnGroup::new("Q1", ids(&["jan", "feb", "mar"]))
        .collapsible(ids(&["jan", "feb", "mar"]), Vec::new());
    with(&view, cx, |state, cx| state.set_column_groups(vec![vec![all]], cx));
    with(&view, cx, |state, cx| state.set_column_group_open("Q1", false, cx));
    let columns = shown(&view, cx);
    assert_eq!(&columns[..3], ["name", "jan", "q1"]);
}

#[ui::test]
fn a_closed_group_whose_total_the_user_hid_keeps_a_column_to_open_it(cx: &mut TestAppContext) {
    let (view, cx) = grouped(cx);
    with(&view, cx, |state, cx| state.set_column_group_open("Q1", false, cx));
    assert_eq!(shown(&view, cx), ["name", "q1", "apr", "may", "jun"]);
    // The user hides the total: the group keeps its first month, and
    // its toggle with it.
    with(&view, cx, |state, cx| state.hide_column(1, cx));
    assert_eq!(shown(&view, cx), ["name", "jan", "apr", "may", "jun"]);
    let hidden = view.read_with(cx, |view, cx| view.state().read(cx).hidden_columns());
    assert_eq!(hidden, ids(&["q1"]), "the total is the user's to show");
    view.update(cx, |_, cx| cx.notify());
    settle(cx);
    assert!(cx.debug_bounds("group-toggle-0").is_some(), "the toggle stays");
    // Opened, the months show; closed again, the first month stays.
    with(&view, cx, |state, cx| state.toggle_column_group("Q1", cx));
    assert_eq!(shown(&view, cx), ["name", "jan", "feb", "mar", "apr", "may", "jun"]);
    with(&view, cx, |state, cx| state.set_column_group_open("Q1", false, cx));
    assert_eq!(shown(&view, cx), ["name", "jan", "apr", "may", "jun"]);
    // Shown again, the total takes the month's place.
    with(&view, cx, |state, cx| state.show_column(&ColumnId::new("q1"), 2, cx));
    assert_eq!(shown(&view, cx), ["name", "q1", "apr", "may", "jun"]);
}

#[ui::test]
fn nested_groups_hide_what_either_hides(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, quarters(5));
    let half = ColumnGroup::new("H1", ids(&["jan", "feb", "mar", "q1", "apr", "may", "jun", "q2"]))
        .collapsible(ids(&["jan", "feb", "mar", "apr", "may", "jun"]), Vec::new());
    let mut levels = vec![vec![half]];
    levels.extend(groups());
    with(&view, cx, |state, cx| state.set_column_groups(levels, cx));
    with(&view, cx, |state, cx| state.set_column_group_open("H1", false, cx));
    // Closing the half leaves the quarters' totals hidden too, since the
    // quarters are open: the half keeps its first column, until a
    // quarter closed shows its total.
    assert_eq!(shown(&view, cx), ["name", "jan"]);
    with(&view, cx, |state, cx| state.set_column_group_open("Q2", false, cx));
    assert_eq!(shown(&view, cx), ["name", "q2"]);
    with(&view, cx, |state, cx| state.set_column_group_open("H1", true, cx));
    assert_eq!(shown(&view, cx), ["name", "jan", "feb", "mar", "q2"]);
}

#[ui::test]
fn a_saved_view_keeps_closed_groups_and_one_for_an_unknown_group_loads(cx: &mut TestAppContext) {
    let (view, cx) = grouped(cx);
    with(&view, cx, |state, cx| state.set_column_group_open("Q2", false, cx));
    let mut saved = with(&view, cx, |state, _| state.view_state());
    assert_eq!(saved.closed_groups, ["Q2"]);
    with(&view, cx, |state, cx| state.set_column_group_open("Q2", true, cx));
    with(&view, cx, |state, cx| state.set_view_state(&saved, cx));
    assert_eq!(shown(&view, cx), ["name", "jan", "feb", "mar", "q2"]);
    // Opened after loading, its months come back.
    with(&view, cx, |state, cx| state.set_column_group_open("Q2", true, cx));
    assert_eq!(shown(&view, cx), ["name", "jan", "feb", "mar", "apr", "may", "jun"]);
    saved.closed_groups = vec!["Nowhere".into()];
    with(&view, cx, |state, cx| state.set_view_state(&saved, cx));
    assert_eq!(with(&view, cx, |state, _| state.column_group_open("Nowhere")), None);
    assert_eq!(with(&view, cx, |state, _| state.column_group_open("Q2")), Some(true));
}

#[ui::test]
fn a_sort_on_a_hidden_month_still_applies(cx: &mut TestAppContext) {
    let (view, cx) = grouped(cx);
    with(&view, cx, |state, cx| state.sort(1, Some(Direction::Descending), cx));
    with(&view, cx, |state, cx| state.set_column_group_open("Q1", false, cx));
    assert_eq!(with(&view, cx, |state, _| state.cell_text(0, 0)), "r19");
}

#[ui::test]
fn the_toggle_is_a_button_that_says_whether_its_group_is_open(cx: &mut TestAppContext) {
    let (view, cx) = grouped(cx);
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    settle(cx);
    let toggles = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
        let toggles = nodes.into_iter().filter(|node| node.role == AccessibleRole::GroupToggle);
        toggles.map(|node| (node.label, node.expanded)).collect::<Vec<_>>()
    };
    let named = toggles(&view, cx);
    assert_eq!(
        named,
        [("Collapse Q1".to_owned(), Some(true)), ("Collapse Q2".to_owned(), Some(true))]
    );
    // Pressing the first closes Q1 and says so.
    let at = cx.debug_bounds("group-toggle-0").expect("Q1's toggle is drawn");
    cx.simulate_mouse_move(at.center(), None, Modifiers::none());
    cx.simulate_click(at.center(), Modifiers::none());
    settle(cx);
    settle(cx);
    assert_eq!(with(&view, cx, |state, _| state.column_group_open("Q1")), Some(false));
    assert_eq!(toggles(&view, cx)[0], ("Expand Q1".to_owned(), Some(false)));
    // A group that cannot collapse has no toggle.
    let plain = ColumnGroup::new("Who", ids(&["name"]));
    with(&view, cx, |state, cx| state.set_column_groups(vec![vec![plain]], cx));
    settle(cx);
    assert!(toggles(&view, cx).is_empty());
    assert!(cx.debug_bounds("group-toggle-0").is_none());
}

#[ui::test]
fn closing_keeps_the_groups_first_column_at_the_start_when_scrolled_past(cx: &mut TestAppContext) {
    let (view, cx) = grouped(cx);
    // Wide later columns leave room to scroll.
    with(&view, cx, |state, cx| (4..7).for_each(|at| state.set_width(at, 60.0, cx)));
    // Scrolled into the middle of Q1's months.
    let feb = view.read_with(cx, |view, _| view.cell_bounds(0, 2)).unwrap();
    let name = view.read_with(cx, |view, _| view.cell_bounds(0, 0)).unwrap();
    let into = f64::from(f32::from(feb.origin.x - name.origin.x));
    with(&view, cx, |state, cx| state.scroll_to(into, 0.0, cx));
    with(&view, cx, |state, cx| state.set_column_group_open("Q1", false, cx));
    common::next_frames(cx);
    // The total, the group's first column now, starts the scrolled part,
    // where the names were before scrolling.
    let total = view.read_with(cx, |view, _| view.cell_bounds(0, 1)).unwrap();
    let (x, start) = (f32::from(total.origin.x), f32::from(name.origin.x));
    assert!((x - start).abs() < 1.0, "the total is at {x}, the scrolled part starts at {start}");
}
