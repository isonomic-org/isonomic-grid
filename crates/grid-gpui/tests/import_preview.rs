// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The import preview in a headless window: each column's inferred
//! type in a labeled select, changed with the pointer before the text
//! is loaded.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::settle;
use grid_core::{ColumnType, Limits, Value};
use grid_formats::InferOptions;
use grid_gpui::{ImportEvent, ImportPreviewView};
use ui::test::TestQueryExt as _;
use ui::{Entity, Modifiers, Role, TestAppContext, VisualTestContext};

const TEXT: &str = "code,name,joined\n007,Ada,2026-01-05\n012,Grace,2026-02-11\n100,Alan,\n";

fn open(cx: &mut TestAppContext) -> (Entity<ImportPreviewView>, &mut VisualTestContext) {
    open_with(cx, Limits::default())
}

fn open_with(
    cx: &mut TestAppContext,
    limits: Limits,
) -> (Entity<ImportPreviewView>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let options = InferOptions::new().keep_leading_zeros(false);
    let (view, cx) = cx.add_window_view(move |_, _| {
        ImportPreviewView::new(TEXT.to_owned(), ',', &options, limits)
    });
    settle(cx);
    (view, cx)
}

fn events(
    view: &Entity<ImportPreviewView>,
    cx: &mut VisualTestContext,
) -> Rc<RefCell<Vec<ImportEvent>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let events = seen.clone();
    cx.update(|_, cx| {
        cx.subscribe(view, move |_, event: &ImportEvent, _| events.borrow_mut().push(event.clone()))
            .detach()
    });
    seen
}

fn press(cx: &mut VisualTestContext, role: Role, label: &str) {
    common::next_frames(cx);
    let at = cx.update(|window, _| {
        let found = window.find_all_by_role(role);
        found.iter().find(|node| node.label() == Some(label)).map(|node| node.bounds().center())
    });
    let at = at.unwrap_or_else(|| panic!("a {role:?} named {label}"));
    cx.simulate_mouse_move(at, None, Modifiers::none());
    cx.simulate_click(at, Modifiers::none());
    settle(cx);
}

#[ui::test]
fn a_columns_type_is_chosen_in_its_select_before_the_text_loads(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let said = events(&view, cx);
    let types = |view: &Entity<ImportPreviewView>, cx: &mut VisualTestContext| {
        view.read_with(cx, |view, _| {
            view.preview().columns.iter().map(|column| column.spec.ty).collect::<Vec<_>>()
        })
    };
    assert_eq!(types(&view, cx), [ColumnType::Int, ColumnType::Text, ColumnType::Date]);
    assert_eq!(view.read_with(cx, |view, _| view.heading()), "Import 3 rows");
    assert_eq!(
        view.read_with(cx, |view, _| view.first_rows()[0].clone()),
        ["007", "Ada", "2026-01-05"]
    );
    // The code keeps its leading zeros as text.
    press(cx, Role::Button, "Type of code");
    press(cx, Role::MenuItem, "Text");
    assert_eq!(types(&view, cx)[0], ColumnType::Text);
    press(cx, Role::Button, "Import");
    let said = said.borrow();
    let Some(ImportEvent::Loaded(loaded)) = said.last() else { panic!("loaded") };
    assert_eq!(loaded.table.len(), 3);
    assert_eq!(loaded.table.get(0, 0), Value::text("007"));
    assert!(loaded.downgraded.is_empty());
}

#[ui::test]
fn cancel_says_so(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let said = events(&view, cx);
    press(cx, Role::Button, "Cancel");
    assert!(matches!(said.borrow().last(), Some(ImportEvent::Cancelled)));
}

#[ui::test]
fn a_load_past_the_row_limit_stays_and_says_why(cx: &mut TestAppContext) {
    let (view, cx) = open_with(cx, Limits { rows: 2, ..Limits::default() });
    let said = events(&view, cx);
    press(cx, Role::Button, "Import");
    assert!(said.borrow().is_empty(), "nothing loaded");
    let why = view.read_with(cx, |view, _| view.failure().map(str::to_owned));
    assert!(why.is_some_and(|why| why.starts_with("Could not import")));
}
