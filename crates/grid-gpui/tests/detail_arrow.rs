// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The arrow on a row that can show a detail band, its keys, what
//! assistive technology is told, and a band that keeps to its row when
//! rows are added or deleted above it.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{keys, open, open_table, settle};
use grid_core::*;
use grid_gpui::{GridState, GridView};
use ui::{
    Entity, InteractiveElement as _, IntoElement as _, Modifiers, ParentElement as _, Styled as _,
    TestAppContext, VisualTestContext, point, px,
};

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    settle(cx);
    settle(cx);
    out
}

fn give_bands(view: &Entity<GridView>, cx: &mut VisualTestContext) {
    view.update(cx, |view, _| {
        view.set_detail(|id, _, _| {
            ui::div()
                .debug_selector(move || format!("detail-{}", id.0))
                .size_full()
                .child(format!("Detail of {}", id.0))
                .into_any_element()
        })
    });
    with(view, cx, |state, cx| state.set_detail_rems(Some(4.0), cx));
}

fn drawn(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize) -> String {
    view.update(cx, |view, cx| view.drawn_text(row, 0, cx)).unwrap_or_default()
}

fn band(cx: &mut VisualTestContext, id: RowId) -> Option<ui::Bounds<ui::Pixels>> {
    cx.debug_bounds(Box::leak(format!("detail-{}", id.0).into_boxed_str()))
}

fn top(view: &Entity<GridView>, cx: &mut VisualTestContext, row: usize) -> f32 {
    f32::from(view.read_with(cx, |view, _| view.cell_bounds(row, 0)).unwrap().origin.y)
}

#[ui::test]
fn a_row_that_can_show_a_band_has_an_arrow_that_turns(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 10);
    // No bands: no arrow.
    assert_eq!(drawn(&view, cx, 0), "row 000000");
    give_bands(&view, cx);
    assert_eq!(drawn(&view, cx, 0), "▸ row 000000");
    // Only the first column has it; a copy or an editor gets the text.
    assert_eq!(with(&view, cx, |state, _| state.cell_text(0, 1)), "core");
    assert_eq!(with(&view, cx, |state, _| state.plain_text(0, 0)), "row 000000");
    let id = with(&view, cx, |state, _| state.row_id(0)).unwrap();
    with(&view, cx, |state, cx| state.set_detail_open(id, true, cx));
    // The line drawn turns at once, though the row's data is the same.
    assert_eq!(drawn(&view, cx, 0), "▾ row 000000");
    assert_eq!(drawn(&view, cx, 1), "▸ row 000001");
    // A pinned row shows no band, so it has no arrow.
    with(&view, cx, |state, cx| state.pin_rows(1, 0, cx));
    assert_eq!(drawn(&view, cx, 0), "row 000000");
}

#[ui::test]
fn a_press_on_the_arrow_opens_the_band_and_one_on_the_text_selects(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 10);
    give_bands(&view, cx);
    let id = with(&view, cx, |state, _| state.row_id(3)).unwrap();
    let cell = view.read_with(cx, |view, _| view.cell_bounds(3, 0)).unwrap();
    let arrow = cell.origin + point(px(8.), cell.size.height / 2.);
    cx.simulate_click(arrow, Modifiers::none());
    settle(cx);
    settle(cx);
    assert!(with(&view, cx, |state, _| state.is_detail_open(id)));
    assert!(band(cx, id).is_some());
    cx.simulate_click(arrow, Modifiers::none());
    settle(cx);
    assert!(!with(&view, cx, |state, _| state.is_detail_open(id)));
    // On the text, a press selects the cell and leaves the band be.
    let text = cell.origin + point(cell.size.width - px(4.), cell.size.height / 2.);
    cx.simulate_click(text, Modifiers::none());
    settle(cx);
    assert!(!with(&view, cx, |state, _| state.is_detail_open(id)));
    assert_eq!(common::active(&view, cx).row, 3);
}

#[ui::test]
fn alt_enter_toggles_the_band_and_not_a_cell_being_edited(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 10);
    give_bands(&view, cx);
    let id = with(&view, cx, |state, _| state.row_id(0)).unwrap();
    keys(cx, "alt-enter");
    assert!(with(&view, cx, |state, _| state.is_detail_open(id)));
    keys(cx, "alt-enter");
    assert!(!with(&view, cx, |state, _| state.is_detail_open(id)));
    keys(cx, "f2");
    keys(cx, "alt-enter");
    assert!(!with(&view, cx, |state, _| state.is_detail_open(id)));
}

/// a (b), c: names, each with its parent's ID.
fn family() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("parent", "Parent", ColumnType::Ref),
    ]);
    let a = table.push(&[Value::text("a"), Value::Null]).unwrap();
    table.push(&[Value::text("b"), Value::Ref(a.0)]).unwrap();
    table.push(&[Value::text("c"), Value::Null]).unwrap();
    table
}

#[ui::test]
fn in_a_tree_alt_arrows_open_the_tree_and_alt_enter_the_band(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, family());
    give_bands(&view, cx);
    with(&view, cx, |state, cx| state.set_tree(Some(ColumnId::new("parent")), cx));
    // A hollow arrow for the band, then the tree's own.
    assert_eq!(drawn(&view, cx, 0), "▹ ▾ a");
    assert_eq!(drawn(&view, cx, 1), "▹      b");
    let a = with(&view, cx, |state, _| state.row_id(0)).unwrap();
    keys(cx, "alt-left");
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 2);
    assert!(!with(&view, cx, |state, _| state.is_detail_open(a)));
    keys(cx, "alt-right");
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 3);
    keys(cx, "alt-enter");
    assert!(with(&view, cx, |state, _| state.is_detail_open(a)));
    assert_eq!(drawn(&view, cx, 0), "▿ ▾ a");
    // The tree's arrow, after the band's, still closes the tree row.
    let cell = view.read_with(cx, |view, _| view.cell_bounds(0, 0)).unwrap();
    let rem = 16.0;
    let tree_arrow = cell.origin + point(px(1.5 * rem), px(4.));
    cx.simulate_click(tree_arrow, Modifiers::none());
    settle(cx);
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 2);
    assert!(with(&view, cx, |state, _| state.is_detail_open(a)));
    // And the band's arrow closes the band.
    let detail_arrow = cell.origin + point(px(6.), px(4.));
    cx.simulate_click(detail_arrow, Modifiers::none());
    settle(cx);
    assert!(!with(&view, cx, |state, _| state.is_detail_open(a)));
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 2);
}

#[ui::test]
fn assistive_technology_is_told_whether_a_rows_details_are_open(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 5);
    give_bands(&view, cx);
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    let id = with(&view, cx, |state, _| state.row_id(1)).unwrap();
    with(&view, cx, |state, cx| state.set_detail_open(id, true, cx));
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let first = |row: usize| {
        nodes.iter().find(|node| node.row == Some(row) && node.column == 0).unwrap().clone()
    };
    assert_eq!(first(0).details, Some(false));
    assert_eq!(first(1).details, Some(true));
    // The cell's value is its text, without the arrow.
    assert_eq!(first(1).value, "row 000001");
    let other = nodes.iter().find(|node| node.row == Some(1) && node.column == 1).unwrap();
    assert_eq!(other.details, None);
}

#[ui::test]
fn a_band_stays_under_its_row_in_the_frame_a_row_above_is_deleted(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 30);
    // Every band the view asks the host for, in every frame drawn.
    let asked = Rc::new(RefCell::new(Vec::new()));
    let log = asked.clone();
    view.update(cx, |view, _| {
        view.set_detail(move |id, _, _| {
            log.borrow_mut().push(id);
            ui::div()
                .debug_selector(move || format!("detail-{}", id.0))
                .size_full()
                .into_any_element()
        })
    });
    with(&view, cx, |state, cx| state.set_detail_rems(Some(4.0), cx));
    let id = with(&view, cx, |state, _| state.row_id(7)).unwrap();
    with(&view, cx, |state, cx| state.set_detail_open(id, true, cx));
    let row_height =
        f32::from(view.read_with(cx, |view, _| view.cell_bounds(7, 0)).unwrap().size.height);
    for (row, below, at) in [(2, false, 6), (0, true, 7)] {
        asked.borrow_mut().clear();
        // Delete row 2, then add a row above the first: the window
        // draws at once, and every frame asks for this row's band alone.
        view.update(cx, |view, cx| {
            view.state().update(cx, |state, cx| {
                state.click(grid_interact::Cell { row, column: 0 }, false, false, cx);
                match below {
                    false => drop(state.delete_rows(cx)),
                    true => drop(state.insert_row(false, cx)),
                }
            })
        });
        settle(cx);
        let asked = asked.borrow().clone();
        assert!(!asked.is_empty() && asked.iter().all(|asked| *asked == id), "{asked:?} {id:?}");
        let band = band(cx, id).unwrap();
        let under = top(&view, cx, at) + row_height;
        assert!((f32::from(band.origin.y) - under).abs() < 1.0, "{band:?} {under}");
    }
}

#[ui::test]
fn a_yes_or_no_first_column_keeps_its_box_and_the_band_opens_by_key(cx: &mut TestAppContext) {
    let mut table = Table::new(vec![
        ColumnSpec::new("done", "Done", ColumnType::Bool),
        ColumnSpec::new("name", "Name", ColumnType::Text),
    ]);
    for name in ["a", "b"] {
        table.push(&[Value::Bool(false), Value::text(name)]).unwrap();
    }
    let (view, cx) = open_table(cx, table);
    give_bands(&view, cx);
    let id = with(&view, cx, |state, _| state.row_id(0)).unwrap();
    let cell = view.read_with(cx, |view, _| view.cell_bounds(0, 0)).unwrap();
    cx.simulate_click(cell.origin + point(px(8.), px(8.)), Modifiers::none());
    settle(cx);
    // The press flips the box and opens no band.
    assert_eq!(with(&view, cx, |state, _| state.cell_text(0, 0)), "true");
    assert!(!with(&view, cx, |state, _| state.is_detail_open(id)));
    keys(cx, "alt-enter");
    assert!(with(&view, cx, |state, _| state.is_detail_open(id)));
}

#[ui::test]
fn a_pinned_row_shows_no_band_and_its_keys_open_none(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 5);
    give_bands(&view, cx);
    with(&view, cx, |state, cx| state.pin_rows(1, 0, cx));
    let id = with(&view, cx, |state, _| state.row_id(0)).unwrap();
    keys(cx, "alt-enter");
    keys(cx, "alt-right");
    assert!(!with(&view, cx, |state, _| state.is_detail_open(id)));
    assert!(!with(&view, cx, |state, cx| state.toggle_detail(0, cx)));
}

#[ui::test]
fn a_row_says_it_is_expanded_by_its_tree_first_and_else_by_its_band(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, family());
    give_bands(&view, cx);
    with(&view, cx, |state, cx| state.set_tree(Some(ColumnId::new("parent")), cx));
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    // a has b under it, open; its band is closed. b has nothing under it.
    let b = with(&view, cx, |state, _| state.row_id(1)).unwrap();
    with(&view, cx, |state, cx| state.set_detail_open(b, true, cx));
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let first = |row: usize| {
        nodes.iter().find(|node| node.row == Some(row) && node.column == 0).unwrap().clone()
    };
    assert_eq!((first(0).expanded, first(0).details), (Some(true), Some(false)));
    assert_eq!((first(1).expanded, first(1).details), (Some(true), Some(true)));
    assert_eq!((first(2).expanded, first(2).details), (Some(false), Some(false)));
}
