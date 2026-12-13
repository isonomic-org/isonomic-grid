// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The row boxes' states: rows a host's rule keeps from being
//! selected, a box held by the pointer, and the focus ring on the box
//! the keyboard ticked.

extern crate ui as gpui;

mod common;

use common::{keys, open, settle};
use grid_core::{ColumnId, Expansion, RowId, ViewQuery};
use grid_gpui::{AccessibleRole, CheckState, GridView};
use ui::{
    CursorStyle, Entity, Modifiers, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent,
    Pixels, Point, VisualTestContext,
};

fn on_box(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    row: Option<usize>,
) -> Point<Pixels> {
    view.read_with(cx, |view, _| view.row_checkbox_bounds(row)).expect("drawn").center()
}

fn press(view: &Entity<GridView>, cx: &mut VisualTestContext, row: Option<usize>, shift: bool) {
    let at = on_box(view, cx, row);
    cx.simulate_click(at, if shift { Modifiers::shift() } else { Modifiers::none() });
    settle(cx);
}

/// Shows the boxes and turns down rows 1 and 3, by their IDs.
fn ruled(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<RowId> {
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.set_row_checkboxes(true, cx);
            let out: Vec<RowId> = [1, 3].iter().filter_map(|row| state.row_id(*row)).collect();
            let kept = out.clone();
            state.set_row_selectable(move |id| !kept.contains(&id), cx);
            out
        })
    })
}

fn selected(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<usize> {
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, _| {
            (0..state.row_count()).filter(|row| state.is_row_selected(*row)).collect()
        })
    })
}

fn header(view: &Entity<GridView>, cx: &mut VisualTestContext) -> CheckState {
    view.update(cx, |view, cx| view.state().update(cx, |state, _| state.all_rows_state()))
}

fn count(view: &Entity<GridView>, cx: &mut VisualTestContext) -> usize {
    view.update(cx, |view, cx| view.state().update(cx, |state, _| state.row_selection_count()))
}

#[ui::test]
fn a_row_the_rule_turns_down_draws_a_disabled_box_that_ignores_presses(
    cx: &mut gpui::TestAppContext,
) {
    let (view, cx) = open(cx, 6);
    let out = ruled(&view, cx);
    settle(cx);
    assert!(view.read_with(cx, |view, _| view.row_checkbox_disabled(1)));
    assert!(!view.read_with(cx, |view, _| view.row_checkbox_disabled(0)));
    let can = view.read_with(cx, |view, cx| view.state().read(cx).is_row_selectable(out[0]));
    assert!(!can);

    press(&view, cx, Some(1), false);
    assert_eq!(selected(&view, cx), Vec::<usize>::new(), "a press does nothing");

    // The keyboard cannot tick it either.
    keys(cx, "down");
    keys(cx, "secondary-shift-space");
    assert_eq!(selected(&view, cx), Vec::<usize>::new());

    // A Shift run steps over the rows turned down.
    press(&view, cx, Some(0), false);
    press(&view, cx, Some(4), true);
    assert_eq!(selected(&view, cx), vec![0, 2, 4]);
}

#[ui::test]
fn the_not_allowed_cursor_shows_over_a_disabled_box(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 6);
    ruled(&view, cx);
    settle(cx);
    for (row, cursor) in [(1, CursorStyle::OperationNotAllowed), (2, CursorStyle::PointingHand)] {
        let at = on_box(&view, cx, Some(row));
        cx.simulate_event(MouseMoveEvent { position: at, ..Default::default() });
        settle(cx);
        assert_eq!(view.read_with(cx, |view, cx| view.pointer_cursor(cx)), cursor, "row {row}");
    }
}

#[ui::test]
fn select_all_leaves_out_the_rows_the_rule_turns_down(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 6);
    ruled(&view, cx);
    settle(cx);
    press(&view, cx, None, false);
    assert_eq!(selected(&view, cx), vec![0, 2, 4, 5]);
    assert_eq!(count(&view, cx), 4);
    assert_eq!(header(&view, cx), CheckState::Checked, "every row that can be is");

    press(&view, cx, Some(2), false);
    assert_eq!(header(&view, cx), CheckState::Mixed);
    press(&view, cx, Some(2), false);
    assert_eq!(header(&view, cx), CheckState::Checked);
    press(&view, cx, None, false);
    assert_eq!(selected(&view, cx), Vec::<usize>::new());
    assert_eq!(header(&view, cx), CheckState::Empty);

    // Taking the rule away lets every row be selected again.
    press(&view, cx, None, false);
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.clear_row_selectable(cx)));
    settle(cx);
    assert_eq!(selected(&view, cx), (0..6).collect::<Vec<_>>());
    assert!(!view.read_with(cx, |view, _| view.row_checkbox_disabled(1)));
}

#[ui::test]
fn a_disabled_box_reads_as_read_only_to_assistive_technology(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 6);
    ruled(&view, cx);
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    settle(cx);
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let boxes: Vec<_> = nodes.iter().filter(|node| node.role == AccessibleRole::CheckBox).collect();
    let row = |at: usize| boxes.iter().find(|node| node.row == Some(at)).expect("a box");
    assert!(row(1).read_only);
    assert_eq!(row(1).description, "Cannot be selected");
    assert!(!row(0).read_only);
}

#[ui::test]
fn a_groups_box_ticks_only_the_rows_that_can_be(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 6);
    let out = ruled(&view, cx)[0];
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let group_by = vec![ColumnId::new("team")];
            let query = ViewQuery { group_by, expanded: Expansion::All, ..Default::default() };
            state.set_query(query, cx);
        })
    });
    settle(cx);
    // The "apps" group holds rows 1 and 4; row 1 is turned down.
    let (group, ids) = view.update(cx, |view, cx| {
        view.state().update(cx, |state, _| {
            let group = (0..state.row_count()).find(|row| {
                state.group_row_ids(*row).is_some_and(|ids| ids.len() == 2 && ids.contains(&out))
            });
            let ids = group.and_then(|row| state.group_row_ids(row)).unwrap_or_default();
            (group.expect("a group"), ids)
        })
    });
    press(&view, cx, Some(group), false);
    let state = view
        .update(cx, |view, cx| view.state().update(cx, |state, _| state.group_check_state(group)));
    assert_eq!(state, Some(CheckState::Checked), "every row it can tick is ticked");
    let held = view.read_with(cx, |view, cx| {
        ids.iter().filter(|id| view.state().read(cx).row_selection().contains(**id)).count()
    });
    assert_eq!(held, 1, "the row turned down is left out");
}

#[ui::test]
fn a_held_box_draws_pressed_until_let_go(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 6);
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.set_row_checkboxes(true, cx)));
    settle(cx);
    let at = on_box(&view, cx, Some(2));
    cx.simulate_event(MouseMoveEvent { position: at, ..Default::default() });
    let button = MouseButton::Left;
    cx.simulate_event(MouseDownEvent {
        position: at,
        button,
        click_count: 1,
        ..Default::default()
    });
    settle(cx);
    assert!(view.read_with(cx, |view, _| view.row_checkbox_held()));
    assert_eq!(selected(&view, cx), vec![2], "the press ticks it");
    cx.simulate_event(MouseUpEvent { position: at, button, click_count: 1, ..Default::default() });
    settle(cx);
    assert!(!view.read_with(cx, |view, _| view.row_checkbox_held()));
}

#[ui::test]
fn the_box_the_keyboard_ticked_shows_the_focus_ring(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open(cx, 6);
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.set_row_checkboxes(true, cx)));
    settle(cx);
    keys(cx, "down down");
    keys(cx, "secondary-shift-space");
    assert_eq!(selected(&view, cx), vec![2]);
    assert!(view.read_with(cx, |view, _| view.row_checkbox_keyed(2)));
    // Moving on takes the ring away; a press on a box does too.
    keys(cx, "down");
    assert!(!view.read_with(cx, |view, _| view.row_checkbox_keyed(2)));
    keys(cx, "secondary-shift-space");
    assert!(view.read_with(cx, |view, _| view.row_checkbox_keyed(3)));
    press(&view, cx, Some(0), false);
    assert!(!view.read_with(cx, |view, _| view.row_checkbox_keyed(3)));
}
