// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The editors by type in a headless window: a choice list, a month of
//! days, and the reason a commit was refused, driven by keys alone and
//! by the pointer.

extern crate ui as gpui;

mod common;

use common::{active, click, keys, next_frames, open_table, settle, text};
use grid_core::{ColumnSpec, ColumnType, FilterContext, Rule, Table, Value};
use grid_formats::days_from_date;
use grid_gpui::{EditorKind, GridState, GridView};
use grid_interact::Cell;
use ui::{Entity, Modifiers, TestAppContext, VisualTestContext};

fn table() -> Table {
    let specs = vec![
        ColumnSpec::new("status", "Status", ColumnType::Choice)
            .choices(&["Open", "Reopened", "Closed", "Done"]),
        ColumnSpec::new("tags", "Tags", ColumnType::Choices).choices(&["Red", "Green", "Blue"]),
        ColumnSpec::new("due", "Due", ColumnType::Date),
        ColumnSpec::new("at", "At", ColumnType::DateTime),
        ColumnSpec::new("n", "N", ColumnType::Int).rule(Rule::AtMost(Value::Int(100))),
    ];
    let mut table = Table::new(specs);
    for _ in 0..4 {
        table.push(&[Value::Null, Value::Null, Value::Null, Value::Null, Value::Null]).unwrap();
    }
    table
}

fn with<T>(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    f: impl FnOnce(&mut GridState, &mut ui::Context<GridState>) -> T,
) -> T {
    let out = view.update(cx, |view, cx| view.state().update(cx, f));
    settle(cx);
    out
}

fn press(cx: &mut VisualTestContext, selector: &'static str) {
    let bounds = cx.debug_bounds(selector).unwrap_or_else(|| panic!("{selector} is not drawn"));
    cx.simulate_mouse_move(bounds.center(), None, Modifiers::default());
    cx.simulate_click(bounds.center(), Modifiers::default());
    settle(cx);
}

fn day(year: i32, month: u32, date: u32) -> i32 {
    days_from_date(year, month, date).unwrap()
}

fn on(today: i32) -> FilterContext {
    FilterContext { today, utc_offset_minutes: 0, week_start: 0 }
}

#[ui::test]
fn a_choice_is_typed_narrowed_and_picked_with_keys(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    click(&view, cx, 0, 0, Modifiers::none());
    cx.simulate_input("o");
    settle(cx);
    assert_eq!(with(&view, cx, |state, _| state.editor_kind()), Some(EditorKind::Choice));
    let listed = with(&view, cx, |state, _| state.editor_choices());
    let labels: Vec<&str> = listed.iter().map(|(_, label)| label.as_str()).collect();
    assert_eq!(labels, ["Open", "Reopened", "Closed", "Done"], "starts with, then holds");
    assert_eq!(with(&view, cx, |state, _| state.highlighted_choice()), Some(0));
    assert!(cx.debug_bounds("editor-choice-3").is_some(), "the list is drawn under the cell");
    keys(cx, "down down");
    assert_eq!(with(&view, cx, |state, _| state.highlighted_choice()), Some(2));
    assert_eq!(active(&view, cx), Cell { row: 0, column: 0 }, "Down moves in the list");
    keys(cx, "down down down");
    assert_eq!(
        with(&view, cx, |state, _| state.highlighted_choice()),
        Some(3),
        "Down at the bottom stays on the last choice"
    );
    keys(cx, "up");
    keys(cx, "enter");
    assert_eq!(text(&view, cx, 0, 0), "Closed");
    assert_eq!(active(&view, cx), Cell { row: 1, column: 0 }, "Enter commits and moves down");
    assert!(cx.debug_bounds("editor-panel").is_none(), "the list closes with the editor");

    // Typed text that begins a label commits its best match.
    cx.simulate_input("reo");
    settle(cx);
    keys(cx, "tab");
    assert_eq!(text(&view, cx, 1, 0), "Reopened");
    keys(cx, "secondary-z");
    assert_eq!(text(&view, cx, 1, 0), "", "a pick is one step of undo");

    // Nothing matches: the editor stays open with the reason drawn.
    click(&view, cx, 2, 0, Modifiers::none());
    cx.simulate_input("zz");
    settle(cx);
    assert!(with(&view, cx, |state, _| state.editor_choices()).is_empty());
    keys(cx, "enter");
    assert!(with(&view, cx, |state, _| state.editing().and_then(|e| e.error.clone())).is_some());
    assert!(cx.debug_bounds("editor-error").is_some());
    keys(cx, "escape");
    assert_eq!(text(&view, cx, 2, 0), "");
}

#[ui::test]
fn up_from_the_top_highlights_nothing_and_empty_text_clears(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    with(&view, cx, |state, cx| state.set_cell_text(0, 0, "Done", cx)).unwrap();
    click(&view, cx, 0, 0, Modifiers::none());
    keys(cx, "enter");
    // Amending "Done": the exact label is first and highlighted.
    assert_eq!(with(&view, cx, |state, _| state.highlighted_choice()), Some(0));
    keys(cx, "backspace backspace backspace backspace");
    assert_eq!(with(&view, cx, |state, _| state.highlighted_choice()), None);
    keys(cx, "down");
    assert_eq!(with(&view, cx, |state, _| state.highlighted_choice()), Some(0));
    keys(cx, "up");
    assert_eq!(with(&view, cx, |state, _| state.highlighted_choice()), None);
    keys(cx, "enter");
    assert_eq!(text(&view, cx, 0, 0), "", "empty text with nothing highlighted clears");
}

#[ui::test]
fn several_choices_are_picked_one_after_another(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    click(&view, cx, 0, 1, Modifiers::none());
    cx.simulate_input("gr");
    settle(cx);
    keys(cx, "enter");
    assert_eq!(text(&view, cx, 0, 1), "Green");
    click(&view, cx, 0, 1, Modifiers::none());
    keys(cx, "enter");
    cx.simulate_input(";");
    settle(cx);
    let listed = with(&view, cx, |state, _| state.editor_choices());
    assert_eq!(listed, vec![(0, "Red".to_owned()), (2, "Blue".to_owned())], "Green is named");
    press(cx, "editor-choice-1");
    assert_eq!(text(&view, cx, 0, 1), "Green, Blue", "a press picks and commits");
    assert!(with(&view, cx, |state, _| state.editing().is_none()));
    keys(cx, "down");
    assert_eq!(active(&view, cx), Cell { row: 1, column: 1 }, "the keys are the grid's again");
}

#[ui::test]
fn a_date_steps_with_keys_and_is_picked_from_its_month(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    let today = day(2026, 12, 8);
    with(&view, cx, |state, cx| state.set_filter_context(on(today), cx));
    click(&view, cx, 0, 2, Modifiers::none());
    keys(cx, "enter");
    assert_eq!(with(&view, cx, |state, _| state.editor_kind()), Some(EditorKind::Date));
    let (month, picked) = with(&view, cx, |state, _| state.editor_month()).unwrap();
    assert_eq!((month.year, month.month, picked), (2026, 12, None), "an empty date shows today");
    assert!(cx.debug_bounds("editor-day-5-6").is_some(), "six weeks are drawn");
    keys(cx, "down");
    let editing = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        with(view, cx, |state, _| state.editing().map(|e| e.text().to_owned()))
    };
    assert_eq!(editing(&view, cx).as_deref(), Some("2026-12-08"), "from empty, Down is today");
    keys(cx, "down");
    assert_eq!(editing(&view, cx).as_deref(), Some("2026-12-09"), "Down is a day on");
    keys(cx, "up up");
    assert_eq!(editing(&view, cx).as_deref(), Some("2026-12-07"));
    keys(cx, "pagedown");
    assert_eq!(editing(&view, cx).as_deref(), Some("2027-01-07"), "Page Down is a month on");
    keys(cx, "pageup pageup");
    assert_eq!(editing(&view, cx).as_deref(), Some("2026-11-07"));
    keys(cx, "enter");
    assert_eq!(text(&view, cx, 0, 2), "2026-11-07");
    assert_eq!(active(&view, cx), Cell { row: 1, column: 2 });

    // The pointer: a month back, then a day.
    keys(cx, "enter");
    press(cx, "editor-month-back");
    let (month, _) = with(&view, cx, |state, _| state.editor_month()).unwrap();
    assert_eq!(month.month, 11);
    // November 2026 with Monday first: the first week starts on 26 October.
    press(cx, "editor-day-1-2");
    assert_eq!(text(&view, cx, 1, 2), "2026-11-04");
    assert!(with(&view, cx, |state, _| state.editing().is_none()));
}

#[ui::test]
fn the_first_step_from_an_empty_date_is_today(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    with(&view, cx, |state, cx| state.set_filter_context(on(day(2026, 12, 8)), cx));
    // Up from an empty cell lands on today too; a month's step goes
    // a month from today.
    for (row, key, to) in
        [(0, "up", "2026-12-08"), (1, "pageup", "2026-11-08"), (2, "pagedown", "2027-01-08")]
    {
        click(&view, cx, row, 2, Modifiers::none());
        keys(cx, &format!("enter {key} enter"));
        assert_eq!(text(&view, cx, row, 2), to, "{key} from empty");
    }
    // Text that names no day goes to today as well.
    click(&view, cx, 3, 2, Modifiers::none());
    cx.simulate_input("soon");
    keys(cx, "down");
    let edited = with(&view, cx, |state, _| state.editing().map(|e| e.text().to_owned()));
    assert_eq!(edited.as_deref(), Some("2026-12-08"));
    // An empty date-time goes to today at midnight.
    click(&view, cx, 0, 3, Modifiers::none());
    keys(cx, "enter down enter");
    assert_eq!(text(&view, cx, 0, 3), "2026-12-08T00:00:00Z");
}

#[ui::test]
fn a_date_time_keeps_its_time_when_its_day_changes(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    with(&view, cx, |state, cx| state.set_cell_text(0, 3, "2026-12-08T14:30:00Z", cx)).unwrap();
    click(&view, cx, 0, 3, Modifiers::none());
    keys(cx, "enter down enter");
    assert_eq!(text(&view, cx, 0, 3), "2026-12-09T14:30:00Z");
}

#[ui::test]
fn a_line_editor_draws_only_its_refusal(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    click(&view, cx, 0, 4, Modifiers::none());
    cx.simulate_input("5");
    settle(cx);
    assert_eq!(with(&view, cx, |state, _| state.editor_kind()), Some(EditorKind::Line));
    assert!(cx.debug_bounds("editor-panel").is_none(), "a plain editor has no panel");
    keys(cx, "backspace");
    cx.simulate_input("500");
    settle(cx);
    keys(cx, "enter");
    assert!(cx.debug_bounds("editor-error").is_some(), "the rule's reason is drawn");
    let error = with(&view, cx, |state, _| state.editing().and_then(|e| e.error.clone()));
    assert_eq!(error.as_deref(), Some("N must be at most 100"));
    keys(cx, "down");
    assert_eq!(active(&view, cx), Cell { row: 0, column: 4 }, "a refused edit holds the cell");
    keys(cx, "backspace");
    assert!(cx.debug_bounds("editor-panel").is_none(), "a change clears the reason");
    keys(cx, "enter");
    assert_eq!(text(&view, cx, 0, 4), "50");
}

#[ui::test]
fn tab_commits_the_marked_choice_or_day_and_moves_right(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    click(&view, cx, 0, 0, Modifiers::none());
    cx.simulate_input("o");
    settle(cx);
    keys(cx, "down down down");
    assert_eq!(with(&view, cx, |state, _| state.highlighted_choice()), Some(3));
    keys(cx, "tab");
    assert_eq!(text(&view, cx, 0, 0), "Done", "Tab commits the marked choice, not the first");
    assert_eq!(active(&view, cx), Cell { row: 0, column: 1 }, "Tab commits and moves right");
    assert!(with(&view, cx, |state, _| state.editing().is_none()));

    // In a column of several choices, Tab puts the marked one after the `;`.
    with(&view, cx, |state, cx| state.set_cell_text(0, 1, "Red", cx)).unwrap();
    keys(cx, "enter");
    cx.simulate_input(";");
    settle(cx);
    keys(cx, "down down tab");
    assert_eq!(text(&view, cx, 0, 1), "Red, Blue");
    assert_eq!(active(&view, cx), Cell { row: 0, column: 2 });

    // A date stepped with keys is committed by Tab.
    with(&view, cx, |state, cx| state.set_filter_context(on(day(2026, 12, 8)), cx));
    keys(cx, "enter pagedown down tab");
    assert_eq!(text(&view, cx, 0, 2), "2027-01-09");
    assert_eq!(active(&view, cx), Cell { row: 0, column: 3 });
    assert!(cx.debug_bounds("editor-panel").is_none(), "the month closes with the editor");
}

#[ui::test]
fn empty_parts_are_dropped_when_nothing_is_marked(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    let marked = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        with(view, cx, |state, _| state.highlighted_choice())
    };
    // A trailing `;` names nothing more: Enter keeps the named choice.
    click(&view, cx, 0, 1, Modifiers::none());
    cx.simulate_input("Red;");
    settle(cx);
    assert_eq!(marked(&view, cx), None, "nothing is typed after the `;`");
    keys(cx, "enter");
    assert_eq!(text(&view, cx, 0, 1), "Red");
    assert_eq!(active(&view, cx), Cell { row: 1, column: 1 });

    // An empty part between two named choices goes; both stay.
    cx.simulate_input("Red;;Blue;");
    settle(cx);
    assert_eq!(marked(&view, cx), None);
    keys(cx, "enter");
    assert_eq!(text(&view, cx, 1, 1), "Red, Blue");
    assert!(with(&view, cx, |state, _| state.editing().is_none()));
}

fn ruled() -> Table {
    let specs = vec![
        ColumnSpec::new("status", "Status", ColumnType::Choice)
            .choices(&["Open", "Reopened", "Closed", "Done"])
            .rule(Rule::AtMost(Value::Choice(1))),
        ColumnSpec::new("due", "Due", ColumnType::Date)
            .rule(Rule::AtMost(Value::Date(day(2026, 12, 10)))),
    ];
    let mut table = Table::new(specs);
    table.push(&[Value::Null, Value::Null]).unwrap();
    table
}

#[ui::test]
fn a_pick_a_rule_refuses_keeps_the_editor_open_with_its_reason(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, ruled());
    let reason = |view: &Entity<GridView>, cx: &mut VisualTestContext| {
        with(view, cx, |state, _| state.editing().and_then(|e| e.error.clone()))
    };
    click(&view, cx, 0, 0, Modifiers::none());
    keys(cx, "enter");
    let listed = with(&view, cx, |state, _| state.editor_choices());
    let done = listed.iter().position(|(_, label)| label == "Done").unwrap();
    assert!(!with(&view, cx, |state, cx| state.pick_choice(done, cx)), "Done is past the rule");
    assert!(with(&view, cx, |state, _| state.editing().is_some()), "the editor stays open");
    assert!(reason(&view, cx).is_some_and(|reason| reason.contains("at most")));
    assert!(cx.debug_bounds("editor-error").is_some(), "the reason is drawn");
    assert_eq!(text(&view, cx, 0, 0), "", "nothing is written");
    // Begun again, a pick the rule allows commits.
    keys(cx, "escape enter");
    let listed = with(&view, cx, |state, _| state.editor_choices());
    let open = listed.iter().position(|(_, label)| label == "Open").unwrap();
    assert!(with(&view, cx, |state, cx| state.pick_choice(open, cx)));
    assert_eq!(text(&view, cx, 0, 0), "Open");

    // A day past the rule, picked from the month.
    with(&view, cx, |state, cx| state.set_filter_context(on(day(2026, 12, 8)), cx));
    click(&view, cx, 0, 1, Modifiers::none());
    keys(cx, "enter");
    let late = day(2026, 12, 20);
    assert!(!with(&view, cx, |state, cx| state.pick_day(late, cx)), "the 20th is refused");
    assert!(with(&view, cx, |state, _| state.editing().is_some()), "the month stays open");
    assert!(reason(&view, cx).is_some_and(|reason| reason.contains("at most")));
    assert!(cx.debug_bounds("editor-error").is_some());
    assert_eq!(text(&view, cx, 0, 1), "");
    assert!(with(&view, cx, |state, cx| state.pick_day(day(2026, 12, 9), cx)));
    assert_eq!(text(&view, cx, 0, 1), "2026-12-09");
}

#[ui::test]
fn the_panel_is_hidden_while_its_cell_is_scrolled_away(cx: &mut TestAppContext) {
    let mut table = Table::new(vec![ColumnSpec::new("due", "Due", ColumnType::Date)]);
    for _ in 0..200 {
        table.push(&[Value::Null]).unwrap();
    }
    let (view, cx) = open_table(cx, table);
    click(&view, cx, 0, 0, Modifiers::none());
    keys(cx, "enter");
    let panel = cx.debug_bounds("editor-panel").expect("the month is drawn under the cell");
    let cell = view.read_with(cx, |view, _| view.cell_bounds(0, 0)).unwrap();
    assert!(panel.origin.y >= cell.bottom(), "the month hangs below its cell");
    let height = f64::from(f32::from(cell.size.height));
    let scroll = |view: &Entity<GridView>, cx: &mut VisualTestContext, y: f64| {
        view.update(cx, |view, cx| {
            view.state().update(cx, |state, cx| state.scroll_to(0.0, y, cx))
        });
        next_frames(cx);
    };
    scroll(&view, cx, height * 30.0);
    assert!(with(&view, cx, |state, _| state.editing().is_some()), "the edit stays open");
    assert!(cx.debug_bounds("editor-panel").is_none(), "no month over the header");
    assert!(cx.debug_bounds("editor-day-0-0").is_none());

    // Scrolled back, the month is under its cell again.
    scroll(&view, cx, 0.0);
    let panel = cx.debug_bounds("editor-panel").expect("the month is back");
    let cell = view.read_with(cx, |view, _| view.cell_bounds(0, 0)).unwrap();
    assert!(panel.origin.y >= cell.bottom() && panel.origin.y < cell.bottom() + cell.size.height);
}
