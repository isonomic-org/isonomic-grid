// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! A read-only table in a headless window: one whose source takes no
//! edits, or whose every column is read-only. Adding, deleting and
//! filling rows are refused with the reason, from the keyboard and
//! the menu, and the fill handle is not drawn; edits to cells change
//! nothing. A table with only some read-only columns does all of them.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{click, keys, next_frames, open_table, settle, table, text};
use grid_core::{
    Capabilities, ColumnSpec, PagedSource, RequestId, SourceReply, SourceRequest, Table,
};
use grid_gpui::{GridEvent, GridState, GridView};
use grid_interact::Cell;
use grid_query::{DelayedSource, MemorySource, PagedConfig};
use ui::test::TestQueryExt as _;
use ui::{
    AppContext as _, ClipboardItem, Entity, Focusable as _, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, Role, TestAppContext, VisualTestContext,
};

const WHY: &str = "the table is read-only";

/// The common table with every column read-only.
fn locked(rows: usize) -> Table {
    let plain = table(rows);
    let specs = plain.specs().iter().cloned().map(|spec| spec.read_only(true)).collect();
    let mut locked = Table::new(specs);
    for row in 0..plain.len() {
        let values: Vec<_> = (0..3).map(|column| plain.get(row, column)).collect();
        locked.push(&values).unwrap();
    }
    locked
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

/// Every cell shown, row by row.
fn cells(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Vec<String> {
    let rows = with(view, cx, |state, _| state.row_count());
    let mut all = Vec::new();
    for row in 0..rows {
        all.extend((0..3).map(|column| text(view, cx, row, column)));
    }
    all
}

fn refusals(view: &Entity<GridView>, cx: &mut VisualTestContext) -> Rc<RefCell<Vec<String>>> {
    let seen = Rc::new(RefCell::new(Vec::new()));
    let events = seen.clone();
    let state = view.read_with(cx, |view, _| view.state().clone());
    cx.update(|_, cx| {
        cx.subscribe(&state, move |_, event: &GridEvent, _| {
            if let GridEvent::Refused(why) = event {
                events.borrow_mut().push(why.clone());
            }
        })
        .detach()
    });
    seen
}

fn can_undo(view: &Entity<GridView>, cx: &mut VisualTestContext) -> bool {
    view.read_with(cx, |view, cx| view.state().read(cx).can_undo())
}

#[ui::test]
fn rows_are_not_added_deleted_or_filled_from_the_keyboard(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, locked(5));
    assert!(with(&view, cx, |state, _| state.is_read_only()));
    let before = cells(&view, cx);
    let refused = refusals(&view, cx);
    click(&view, cx, 1, 1, Modifiers::none());
    click(&view, cx, 3, 2, Modifiers::shift());
    for key in [
        "secondary-enter",
        "secondary-shift-enter",
        "secondary-backspace",
        "secondary-d",
        "secondary-r",
    ] {
        keys(cx, key);
    }
    assert_eq!(cells(&view, cx), before);
    assert_eq!(*refused.borrow(), vec![WHY.to_owned(); 5]);
    // The same through the state, with nothing selected to seed a fill
    // and past the last row and column.
    with(&view, cx, |state, cx| {
        assert_eq!(state.insert_row(true, cx), None);
        assert_eq!(state.insert_row(false, cx), None);
        assert_eq!(state.delete_rows(cx), 0);
        assert!(!state.fill_to(Cell { row: usize::MAX, column: usize::MAX }, cx));
        state.click(Cell { row: 0, column: 0 }, false, false, cx);
        state.fill_down(cx);
        state.fill_right(cx);
    });
    assert_eq!(cells(&view, cx), before);
    assert_eq!(refused.borrow().len(), 11);
    assert!(refused.borrow().iter().all(|why| why == WHY));
    assert!(!can_undo(&view, cx));
}

#[ui::test]
fn a_read_only_table_has_no_fill_handle(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, locked(8));
    let before = cells(&view, cx);
    let refused = refusals(&view, cx);
    click(&view, cx, 1, 2, Modifiers::none());
    assert!(cx.debug_bounds("fill-handle").is_none(), "no handle is drawn");
    // A drag from where the handle would be selects; it fills nothing.
    let from = view.read_with(cx, |view, _| view.cell_bounds(1, 2)).unwrap().bottom_right();
    let from = from - ui::point(ui::px(1.), ui::px(1.));
    let to = view.read_with(cx, |view, _| view.cell_bounds(5, 2)).unwrap().center();
    let left = MouseButton::Left;
    cx.simulate_event(MouseDownEvent {
        position: from,
        button: left,
        click_count: 1,
        ..Default::default()
    });
    cx.simulate_event(MouseMoveEvent {
        position: to,
        pressed_button: Some(left),
        ..Default::default()
    });
    settle(cx);
    assert!(cx.debug_bounds("fill-preview").is_none(), "no cells are outlined");
    cx.simulate_event(MouseUpEvent { position: to, button: left, ..Default::default() });
    settle(cx);
    assert_eq!(cells(&view, cx), before);
    assert!(refused.borrow().is_empty(), "nothing was pressed: {:?}", refused.borrow());
    assert!(!can_undo(&view, cx));
}

#[ui::test]
fn a_table_with_some_read_only_columns_adds_deletes_and_fills_rows(cx: &mut TestAppContext) {
    // Only the first column is read-only.
    let plain = table(5);
    let specs = plain
        .specs()
        .iter()
        .cloned()
        .enumerate()
        .map(|(at, spec)| spec.read_only(at == 0))
        .collect();
    let mut partly = Table::new(specs);
    for row in 0..plain.len() {
        let values: Vec<_> = (0..3).map(|column| plain.get(row, column)).collect();
        partly.push(&values).unwrap();
    }
    let (view, cx) = open_table(cx, partly);
    assert!(!with(&view, cx, |state, _| state.is_read_only()));
    let refused = refusals(&view, cx);

    // Insert a row below the first, then delete it again.
    click(&view, cx, 0, 1, Modifiers::none());
    keys(cx, "secondary-enter");
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 6);
    assert_eq!(text(&view, cx, 1, 1), "", "the new row is below the one pressed");
    click(&view, cx, 1, 1, Modifiers::none());
    keys(cx, "secondary-backspace");
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 5);

    // The handle is drawn and fills down an editable column.
    let seed = text(&view, cx, 0, 2);
    click(&view, cx, 0, 2, Modifiers::none());
    let from = cx.debug_bounds("fill-handle").expect("the handle is offered").center();
    let to = view.read_with(cx, |view, _| view.cell_bounds(2, 2)).unwrap().center();
    let left = MouseButton::Left;
    cx.simulate_event(MouseDownEvent {
        position: from,
        button: left,
        click_count: 1,
        ..Default::default()
    });
    cx.simulate_event(MouseMoveEvent {
        position: to,
        pressed_button: Some(left),
        ..Default::default()
    });
    settle(cx);
    assert!(cx.debug_bounds("fill-preview").is_some(), "the cells are outlined");
    cx.simulate_event(MouseUpEvent { position: to, button: left, ..Default::default() });
    settle(cx);
    let filled: Vec<String> = (0..3).map(|row| text(&view, cx, row, 2)).collect();
    assert_eq!(filled, [seed.clone(), seed.clone(), seed], "one value is copied down");
    assert!(refused.borrow().is_empty(), "nothing was refused: {:?}", refused.borrow());
    assert!(can_undo(&view, cx));
    keys(cx, "secondary-z");
    let undone: Vec<String> = (0..3).map(|row| text(&view, cx, row, 2)).collect();
    assert_eq!(undone, ["5", "4", "3"], "the fill was one step of undo");
}

/// Opens the menu over a cell with a secondary click and presses the
/// entry with the label given.
fn press_entry(view: &Entity<GridView>, cx: &mut VisualTestContext, label: &str) {
    let at = view.read_with(cx, |view, _| view.cell_bounds(1, 1)).unwrap().center();
    let right = MouseButton::Right;
    cx.simulate_event(MouseDownEvent {
        position: at,
        button: right,
        click_count: 1,
        ..Default::default()
    });
    cx.simulate_event(MouseUpEvent { position: at, button: right, ..Default::default() });
    settle(cx);
    next_frames(cx);
    let entry = cx.update(|window, _| {
        let items = window.find_all_by_role(Role::MenuItem);
        let found = items.iter().find(|item| item.label() == Some(label));
        found.map(|item| item.bounds().center())
    });
    let entry = entry.unwrap_or_else(|| panic!("the menu has {label}"));
    cx.simulate_click(entry, Modifiers::none());
    settle(cx);
    keys(cx, "escape");
}

#[ui::test]
fn the_menu_entries_for_rows_and_fills_are_disabled(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, locked(5));
    let before = cells(&view, cx);
    let refused = refusals(&view, cx);
    // Something to paste, so that an enabled Paste would be refused.
    let clip = ClipboardItem::new_string("a\tb\t1".to_owned());
    cx.update(|_, cx| cx.write_to_clipboard(clip));
    for label in ["Insert row above", "Insert row below", "Delete rows", "Fill down", "Paste"] {
        press_entry(&view, cx, label);
    }
    assert_eq!(cells(&view, cx), before);
    assert!(refused.borrow().is_empty(), "a disabled entry does nothing: {:?}", refused.borrow());
    assert!(!can_undo(&view, cx));
}

#[ui::test]
fn the_menu_entries_work_on_a_table_that_takes_edits(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table(5));
    press_entry(&view, cx, "Insert row above");
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 6);
    assert_eq!(text(&view, cx, 1, 0), "", "the new row is above the one pressed");
}

#[ui::test]
fn cells_take_no_edits_and_copying_still_works(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, locked(4));
    let before = cells(&view, cx);
    let refused = refusals(&view, cx);
    click(&view, cx, 1, 0, Modifiers::none());
    // No editor opens, by key or by typing.
    keys(cx, "f2");
    cx.simulate_input("typed");
    keys(cx, "enter");
    assert!(view.read_with(cx, |view, cx| view.state().read(cx).editing().is_none()));
    let set = with(&view, cx, |state, cx| state.set_cell_text(1, 0, "x", cx));
    assert_eq!(set, Err("the column is read-only".to_owned()));
    // Clearing and cutting pass over every cell; cutting still copies.
    click(&view, cx, 2, 2, Modifiers::shift());
    keys(cx, "delete");
    keys(cx, "backspace");
    keys(cx, "secondary-x");
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|item| item.text()));
    assert_eq!(copied.as_deref(), Some("row 000001\tapps\t3\nrow 000002\tinfra\t2\n"));
    // None of these is refused for the table: cutting a read-only cell
    // leaves it and copies it.
    assert!(refused.borrow().iter().all(|why| why != WHY), "{:?}", refused.borrow());
    // A paste writes nothing, and says the table is read-only.
    let clip = ClipboardItem::new_string("a\tb\t1\nc\td\t2".to_owned());
    cx.update(|_, cx| cx.write_to_clipboard(clip));
    keys(cx, "secondary-v");
    with(&view, cx, |state, cx| state.paste_text("9", cx));
    assert_eq!(cells(&view, cx), before);
    assert!(!can_undo(&view, cx));
    assert_eq!(refused.borrow().iter().filter(|why| *why == WHY).count(), 2);
}

type Source = DelayedSource<MemorySource>;

/// A source that takes no edits, though its columns would.
struct NoEdits(Source);

impl PagedSource for NoEdits {
    fn schema(&self) -> &[ColumnSpec] {
        self.0.schema()
    }
    fn capabilities(&self) -> Capabilities {
        Capabilities { edit: false, ..self.0.capabilities() }
    }
    fn start(&mut self, id: RequestId, request: SourceRequest) {
        self.0.start(id, request);
    }
    fn poll(&mut self) -> Vec<(RequestId, SourceReply)> {
        self.0.poll()
    }
}

#[ui::test]
fn a_source_that_takes_no_edits_is_read_only(cx: &mut TestAppContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let source = DelayedSource::new(MemorySource::new(table(20)), 40);
    let boxed: Box<dyn PagedSource> = Box::new(NoEdits(source.clone()));
    let config = PagedConfig { block_rows: 100, overscan_rows: 100, ..PagedConfig::default() };
    let (view, cx) = cx.add_window_view(move |window, cx| {
        let state = cx.new(|cx| GridState::paged_with(boxed, config, cx));
        let view = GridView::new(state, cx);
        window.focus(&view.focus_handle(cx), cx);
        view
    });
    settle(cx);
    for _ in 0..200 {
        if source.waiting() == 0 {
            break;
        }
        source.advance(40);
        let now = source.now();
        with(&view, cx, |state, cx| state.poll_source(now, cx));
    }
    assert!(with(&view, cx, |state, _| state.is_read_only()));
    let refused = refusals(&view, cx);
    let sent = source.started().len();
    click(&view, cx, 1, 0, Modifiers::none());
    click(&view, cx, 2, 2, Modifiers::shift());
    for key in ["secondary-enter", "secondary-backspace", "secondary-d", "secondary-alt-down"] {
        keys(cx, key);
    }
    assert_eq!(*refused.borrow(), vec![WHY.to_owned(); 4]);
    // A paste is refused as the rows are, before anything is sent.
    click(&view, cx, 1, 0, Modifiers::none());
    with(&view, cx, |state, cx| state.paste_text("x", cx));
    let last = refused.borrow().last().cloned();
    assert_eq!(last.as_deref(), Some(WHY));
    let edits = source.started().into_iter().skip(sent);
    assert_eq!(edits.filter(|(_, request)| matches!(request, SourceRequest::Apply(_))).count(), 0);
    assert_eq!(text(&view, cx, 1, 0), "row 000001");
    assert_eq!(with(&view, cx, |state, _| state.row_count()), 20);
}
