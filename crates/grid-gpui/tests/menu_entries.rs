// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The entries of the cell and column menu that act on the grid's
//! sort, filters, columns, rows and clipboard, opened with a secondary
//! click and pressed in a headless window.

extern crate ui as gpui;

mod common;

use common::{click, open, press_entry, text};
use grid_core::{ColumnId, Condition, Direction, Value};
use grid_gpui::{GridState, GridView};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

fn with<R>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> R,
) -> R {
    view.update(cx, |view, cx| view.state().update(cx, f))
}

#[ui::test]
fn the_sort_entries_add_a_key_and_clear_them_all(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    with(&view, cx, |state, cx| state.sort(1, Some(Direction::Ascending), cx));
    press_entry(&view, cx, (0, 2), "Add to sort");
    let order = with(&view, cx, |state, _| (state.sort_priority(1), state.sort_priority(2)));
    assert_eq!(order, (Some(1), Some(2)), "Team first, then N");
    press_entry(&view, cx, (0, 2), "Clear sort");
    let left = with(&view, cx, |state, _| (state.sorted(1), state.sorted(2)));
    assert_eq!(left, (None, None), "no keys left");
}

#[ui::test]
fn the_sort_entries_sort_each_way_and_take_a_key_out(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    // N counts down from 12, so ascending puts the last row first.
    press_entry(&view, cx, (0, 2), "Sort ascending");
    assert_eq!(with(&view, cx, |state, _| state.sorted(2)), Some(Direction::Ascending));
    assert_eq!(text(&view, cx, 0, 2), "1");
    press_entry(&view, cx, (0, 2), "Sort descending");
    assert_eq!(with(&view, cx, |state, _| state.sorted(2)), Some(Direction::Descending));
    assert_eq!(text(&view, cx, 0, 2), "12");
    press_entry(&view, cx, (0, 1), "Add to sort");
    press_entry(&view, cx, (0, 2), "Remove from sort");
    let left = with(&view, cx, |state, _| (state.sorted(1), state.sorted(2)));
    assert_eq!(left, (Some(Direction::Ascending), None), "only Team is left");
}

#[ui::test]
fn the_filter_entries_open_the_menus_and_clear_every_filter(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    press_entry(&view, cx, (0, 1), "Filter column…");
    assert_eq!(view.read_with(cx, |view, _| view.filter_menu_column()), Some(1));
    common::keys(cx, "escape");
    assert_eq!(view.read_with(cx, |view, _| view.filter_menu_column()), None);

    press_entry(&view, cx, (0, 1), "Filter builder…");
    assert!(view.read_with(cx, |view, _| view.builder_open()), "the builder opens");
    common::keys(cx, "escape");
    assert!(!view.read_with(cx, |view, _| view.builder_open()), "Escape closes it");

    let core = Condition::Equals(Value::text("core"));
    with(&view, cx, |state, cx| {
        assert!(state.set_column_filter(&ColumnId::new("team"), Some(core), cx))
    });
    let big = Condition::AtLeast(Value::Int(8));
    with(&view, cx, |state, cx| {
        assert!(state.set_column_filter(&ColumnId::new("n"), Some(big), cx))
    });
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 2);
    press_entry(&view, cx, (0, 0), "Clear all filters");
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 12, "every row is back");
    assert!(with(&view, cx, |state, _| state.column_filters().is_empty()));
}

#[ui::test]
fn the_column_entries_pin_fit_and_hide(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    press_entry(&view, cx, (0, 1), "Pin columns up to here");
    assert_eq!(with(&view, cx, |state, _| state.pins().0.leading), 2, "Name and Team");

    with(&view, cx, |state, cx| {
        state.set_width(0, 40.0, cx);
        state.set_width(1, 40.0, cx);
    });
    let wide = with(&view, cx, |state, _| state.widths().to_vec());
    press_entry(&view, cx, (0, 0), "Fit column to its text");
    let fitted = with(&view, cx, |state, _| state.widths().to_vec());
    assert!(fitted[0] < wide[0], "Name shrinks to its text: {wide:?} then {fitted:?}");
    assert_eq!(fitted[1], wide[1], "the others stay");
    press_entry(&view, cx, (0, 0), "Fit all columns to the width");
    let all = with(&view, cx, |state, _| state.widths().to_vec());
    assert_ne!(all, fitted, "every column is sized to the window: {fitted:?} then {all:?}");

    press_entry(&view, cx, (0, 2), "Hide column");
    let hidden = with(&view, cx, |state, _| state.hidden_columns());
    assert_eq!(hidden, vec![ColumnId::new("n")], "N is hidden");
}

#[ui::test]
fn the_column_entries_unpin_show_and_keep_fitted(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 12);
    with(&view, cx, |state, cx| state.pin_columns(1, 1, cx));
    press_entry(&view, cx, (0, 1), "Unpin columns");
    let pins = with(&view, cx, |state, _| state.pins().0);
    assert_eq!((pins.leading, pins.trailing), (0, 0), "both ends");

    with(&view, cx, |state, cx| state.hide_column(2, cx));
    press_entry(&view, cx, (0, 0), "Show the hidden column");
    assert!(with(&view, cx, |state, _| state.hidden_columns().is_empty()));
    with(&view, cx, |state, cx| {
        state.hide_column(2, cx);
        state.hide_column(1, cx);
    });
    press_entry(&view, cx, (0, 0), "Show hidden columns");
    assert!(with(&view, cx, |state, _| state.hidden_columns().is_empty()));
    assert_eq!(with(&view, cx, |state, _| state.column_count()), 3);

    press_entry(&view, cx, (0, 0), "Keep columns fitted to the width");
    assert!(with(&view, cx, |state, _| state.fits_width()));
    press_entry(&view, cx, (0, 0), "Keep columns fitted to the width");
    assert!(!with(&view, cx, |state, _| state.fits_width()), "pressed again, it is off");
}

#[ui::test]
fn the_column_entries_rename_insert_and_delete(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    with(&view, cx, |state, cx| {
        state.set_column_renaming(true, cx);
        state.set_column_editing(true, cx);
    });
    let titles = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        with(view, cx, |state, _| {
            let specs = state.table().specs();
            let title = |id: &ColumnId| specs.iter().find(|spec| spec.id == *id).unwrap();
            state.shown_columns().iter().map(|id| title(id).title.clone()).collect::<Vec<_>>()
        })
    };
    press_entry(&view, cx, (0, 1), "Rename column…");
    let field = view.read_with(cx, |view, cx| view.renaming_text(cx));
    assert_eq!(field.as_deref(), Some("Team"), "the field holds the title");
    cx.simulate_input("Squad");
    common::keys(cx, "enter");
    assert_eq!(titles(&view, cx), ["Name", "Squad", "N"]);
    press_entry(&view, cx, (0, 1), "Insert column right…");
    assert_eq!(titles(&view, cx), ["Name", "Squad", "Column 4", "N"]);
    press_entry(&view, cx, (0, 1), "Delete column…");
    assert_eq!(titles(&view, cx), ["Name", "Column 4", "N"]);
}

#[ui::test]
fn the_row_and_clipboard_entries_act_on_the_selection(cx: &mut TestAppContext) {
    let (view, cx) = open(cx, 6);
    click(&view, cx, 1, 0, Modifiers::none());
    press_entry(&view, cx, (1, 0), "Hide rows");
    assert_eq!(with(&view, cx, |state, _| state.hidden_count()), 1);
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 5);
    press_entry(&view, cx, (0, 0), "Show hidden rows");
    assert_eq!(with(&view, cx, |state, _| state.hidden_count()), 0);
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 6, "the row is back");

    click(&view, cx, 0, 0, Modifiers::none());
    press_entry(&view, cx, (0, 0), "Copy");
    let copied = cx
        .update(|_, cx| cx.read_from_clipboard())
        .and_then(|item| item.text())
        .map(|text| text.trim_end().to_owned());
    assert_eq!(copied.as_deref(), Some("row 000000"));
    press_entry(&view, cx, (0, 0), "Cut");
    let cut = cx
        .update(|_, cx| cx.read_from_clipboard())
        .and_then(|item| item.text())
        .map(|text| text.trim_end().to_owned());
    assert_eq!(cut.as_deref(), Some("row 000000"));
    assert_eq!(text(&view, cx, 0, 0), "", "the cell is emptied");
}
