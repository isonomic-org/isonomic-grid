// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Link cells in a headless window: a command press or the open-link
//! key asks the host to open the link; a plain press only selects; a
//! scheme that must not open is refused.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{active, click, keys, open_table, settle};
use grid_core::{ColumnSpec, ColumnType, Table, Value};
use grid_gpui::{AccessibleRole, GridEvent, GridView, LINK_TYPE};
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

fn table() -> Table {
    let mut table = Table::new(vec![
        ColumnSpec::new("site", "Site", ColumnType::Text).type_name(LINK_TYPE),
        ColumnSpec::new("note", "Note", ColumnType::Text),
    ]);
    for (site, note) in [
        ("https://example.org/a", "https://example.org/b"),
        ("javascript:alert(1)", "x"),
        ("ada@example.org", "y"),
    ] {
        table.push(&[Value::text(site), Value::text(note)]).unwrap();
    }
    table
        .push(&[Value::text(&format!("https://a.b/{}", "x".repeat(1 << 19))), Value::Null])
        .unwrap();
    table
}

fn events(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Rc<RefCell<Vec<GridEvent>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let events = seen.clone();
    let state = view.read_with(cx, |view, _| view.state().clone());
    cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &GridEvent, _| {
            if matches!(event, GridEvent::OpenLink(_) | GridEvent::Refused(_)) {
                events.borrow_mut().push(event.clone());
            }
        })
        .detach()
    });
    seen
}

fn command() -> Modifiers {
    Modifiers { platform: true, control: true, ..Default::default() }
}

#[gpui::test]
fn a_command_press_opens_the_link_once_and_a_plain_press_selects(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    let seen = events(&view, cx);
    click(&view, cx, 2, 0, Modifiers::default());
    assert_eq!(active(&view, cx).row, 2);
    assert!(seen.borrow().is_empty(), "a plain press opens nothing");
    click(&view, cx, 0, 0, command());
    assert_eq!(*seen.borrow(), [GridEvent::OpenLink("https://example.org/a".into())]);
    // The selection stays where it was.
    assert_eq!(active(&view, cx).row, 2);
    // A column that is not of links opens nothing, whatever it holds.
    click(&view, cx, 0, 1, command());
    assert_eq!(seen.borrow().len(), 1);
}

#[gpui::test]
fn the_open_link_key_opens_the_active_cell_and_a_bad_scheme_is_refused(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    let seen = events(&view, cx);
    click(&view, cx, 2, 0, Modifiers::default());
    let open = if cfg!(target_os = "macos") { "cmd-alt-enter" } else { "ctrl-alt-enter" };
    keys(cx, open);
    assert_eq!(*seen.borrow(), [GridEvent::OpenLink("mailto:ada@example.org".into())]);
    // Enter edits; it does not open.
    seen.borrow_mut().clear();
    keys(cx, "escape");
    click(&view, cx, 1, 0, command());
    assert!(matches!(seen.borrow().as_slice(), [GridEvent::Refused(_)]));
    // Half a mebibyte of a URL paints and opens nothing.
    seen.borrow_mut().clear();
    click(&view, cx, 3, 0, command());
    settle(cx);
    assert!(!seen.borrow().iter().any(|event| matches!(event, GridEvent::OpenLink(_))));
}

#[gpui::test]
fn a_link_cell_is_a_link_to_assistive_technology(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    settle(cx);
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let first = nodes.iter().find(|node| node.row == Some(0) && node.column == 0).unwrap();
    assert_eq!(first.role, AccessibleRole::Link);
    assert_eq!(first.value, "https://example.org/a");
    let note = nodes.iter().find(|node| node.row == Some(0) && node.column == 1).unwrap();
    assert_eq!(note.role, AccessibleRole::Cell);
    assert_eq!(note.url, None);
}

#[gpui::test]
fn a_link_cell_gives_its_link_apart_from_its_value_and_how_to_open_it(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    settle(cx);
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let at = |row: usize| nodes.iter().find(|n| n.row == Some(row) && n.column == 0).unwrap();
    assert_eq!(at(0).url.as_deref(), Some("https://example.org/a"));
    assert!(at(0).description.starts_with("Link, opens with "), "{}", at(0).description);
    // A bare address opens as mail; its value stays as written.
    assert_eq!(at(2).url.as_deref(), Some("mailto:ada@example.org"));
    assert_eq!(at(2).value, "ada@example.org");
    // A link that would be refused says so and gives no link.
    assert_eq!(at(1).url, None);
    assert_eq!(at(1).description, "Link that cannot be opened");
}

#[gpui::test]
fn a_link_cell_paints_as_a_link_and_takes_edits(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    let state = view.read_with(cx, |view, _| view.state().clone());
    state.update(cx, |state, cx| {
        assert_eq!(state.painter(0), grid_gpui::Painter::Link);
        assert_eq!(state.painter(1), grid_gpui::Painter::Text);
        state.begin_edit(None, cx);
        assert!(state.editing().is_some(), "a link cell is edited as text");
    });
}

#[gpui::test]
fn a_link_column_takes_only_links_and_shows_hosts_readable(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    let state = view.read_with(cx, |view, _| view.state().clone());
    state.update(cx, |state, cx| {
        assert!(state.set_cell_text(0, 0, "javascript:alert(1)", cx).is_err());
        assert!(state.set_cell_text(0, 0, "not a link", cx).is_err());
        assert_eq!(state.table().get(0, 0), Value::text("https://example.org/a"));
        state.set_cell_text(0, 0, "https://xn--bcher-kva.example/", cx).unwrap();
        assert_eq!(state.cell_text(0, 0), "https://bücher.example/");
        // Edited, copied and opened as written.
        assert_eq!(state.plain_text(0, 0), "https://xn--bcher-kva.example/");
        state.set_cell_text(0, 0, "", cx).unwrap();
        assert_eq!(state.table().get(0, 0), Value::Null);
        // Text that is not a link column's takes anything.
        state.set_cell_text(0, 1, "javascript:alert(1)", cx).unwrap();
    });
}
