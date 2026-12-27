// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Changing a column's type from its menu, in a headless window with
//! the component library's root: the dialog, its preview of what would
//! be lost, and the change it makes.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::settle;
use grid_core::*;
use grid_gpui::{ChangeColumnType, GridEvent, GridState, GridView};
use ui::component::Root;
use ui::{AppContext as _, Entity, Focusable as _, Modifiers, TestAppContext, VisualTestContext};

/// A grid of text that reads as numbers but for one cell, in a root.
fn open_root(cx: &mut TestAppContext) -> (Entity<GridView>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let mut table = Table::new(vec![
        ColumnSpec::new("amount", "Amount", ColumnType::Text),
        ColumnSpec::new("note", "Note", ColumnType::Text),
    ]);
    for amount in ["1", "x", "3"] {
        table.push(&[Value::text(amount), Value::text("n")]).unwrap();
    }
    let slot = Rc::new(RefCell::new(None));
    let put = slot.clone();
    let (_, vcx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| {
            let mut state = GridState::new(table, cx);
            state.set_column_editing(true, cx);
            state
        });
        let grid = cx.new(|cx| GridView::new(state, cx));
        window.focus(&grid.focus_handle(cx), cx);
        *put.borrow_mut() = Some(grid.clone());
        Root::new(grid, window, cx)
    });
    settle(vcx);
    let grid = slot.borrow().clone().expect("the grid was made");
    (grid, vcx)
}

fn press(cx: &mut VisualTestContext, selector: &'static str) {
    let at = cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is drawn"));
    cx.simulate_mouse_move(at.center(), None, Modifiers::none());
    cx.simulate_click(at.center(), Modifiers::none());
    settle(cx);
    settle(cx);
}

fn notices(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Rc<RefCell<Vec<String>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let events = seen.clone();
    let state = view.read_with(cx, |view, _| view.state().clone());
    cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &GridEvent, _| {
            if let GridEvent::Notice(text) = event {
                events.borrow_mut().push(text.clone());
            }
        })
        .detach()
    });
    seen
}

fn amount(view: &Entity<GridView>, cx: &mut VisualTestContext) -> (ColumnType, Vec<Value>) {
    view.update(cx, |view, cx| {
        let state = view.state().read(cx);
        let table = state.table();
        (table.specs()[0].ty, (0..3).map(|row| table.get(row, 0)).collect())
    })
}

#[ui::test]
fn the_dialog_previews_the_loss_and_changes_the_type(cx: &mut TestAppContext) {
    let (view, cx) = open_root(cx);
    let seen = notices(&view, cx);
    cx.dispatch_action(ChangeColumnType);
    settle(cx);
    settle(cx);
    assert!(cx.debug_bounds("retype-dialog").is_some(), "the dialog is open");
    // With the type the column has, there is nothing to confirm.
    press(cx, "retype-confirm");
    assert!(cx.debug_bounds("retype-dialog").is_some(), "confirm is disabled");
    assert_eq!(amount(&view, cx).0, ColumnType::Text);
    // Whole numbers: two values convert and one would be lost.
    let preview = view.update(cx, |view, cx| {
        view.state().update(cx, |state, _| state.retype_preview(0, ColumnType::Int))
    });
    let preview = preview.unwrap();
    assert_eq!((preview.converted, preview.lost), (2, 1));
    press(cx, "retype-to-1");
    press(cx, "retype-confirm");
    assert!(cx.debug_bounds("retype-dialog").is_none(), "the dialog closed");
    let (ty, values) = amount(&view, cx);
    assert_eq!(ty, ColumnType::Int);
    assert_eq!(values, [Value::Int(1), Value::Null, Value::Int(3)]);
    assert!(seen.borrow().iter().any(|notice| notice.contains("1 value was lost")), "{seen:?}");
    // Undo puts back the type and every value.
    view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.undo(cx)));
    settle(cx);
    let (ty, values) = amount(&view, cx);
    assert_eq!(ty, ColumnType::Text);
    assert_eq!(values[1], Value::text("x"));
}

#[ui::test]
fn cancel_closes_the_dialog_and_changes_nothing(cx: &mut TestAppContext) {
    let (view, cx) = open_root(cx);
    common::press_entry(&view, cx, (0, 0), "Change type…");
    settle(cx);
    assert!(cx.debug_bounds("retype-dialog").is_some(), "the menu entry opens it");
    press(cx, "retype-to-5");
    press(cx, "retype-cancel");
    assert!(cx.debug_bounds("retype-dialog").is_none());
    assert_eq!(amount(&view, cx).0, ColumnType::Text);
}

#[ui::test]
fn without_a_root_the_grid_says_it_cannot_show_the_dialog(cx: &mut TestAppContext) {
    let (view, cx) = common::open(cx, 3);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.set_column_editing(true, cx))
    });
    let refused = Rc::new(RefCell::new(Vec::new()));
    let events = refused.clone();
    let state = view.read_with(cx, |view, _| view.state().clone());
    cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &GridEvent, _| {
            if let GridEvent::Refused(why) = event {
                events.borrow_mut().push(why.clone());
            }
        })
        .detach()
    });
    cx.dispatch_action(ChangeColumnType);
    settle(cx);
    assert!(cx.debug_bounds("retype-dialog").is_none());
    assert_eq!(refused.borrow().len(), 1, "{refused:?}");
}
