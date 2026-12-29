// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The typed clipboard in a headless window: a copy puts the text and
//! the values on the clipboard, and a paste into the same grid or
//! another keeps the values exactly, under the same checks as any
//! edit, all or nothing.

extern crate ui as gpui;

mod common;

use std::cell::RefCell;
use std::rc::Rc;

use common::{keys, open_table, settle};
use grid_core::{ColumnId, ColumnSpec, ColumnType, Decimal, Format, Rule, Table, Value};
use grid_gpui::{GridEvent, GridState, GridView};
use grid_interact::Cell;
use ui::{
    AppContext as _, ClipboardEntry, ClipboardItem, Entity, TestAppContext, VisualTestContext,
};

const SPAN: i64 = 123_456_789_123_456_789;

fn specs() -> Vec<ColumnSpec> {
    vec![
        ColumnSpec::new("price", "Price", ColumnType::Decimal)
            .format(Format::Currency { symbol: "$".into(), decimals: 2 }),
        ColumnSpec::new("span", "Span", ColumnType::Duration),
        ColumnSpec::new("tags", "Tags", ColumnType::Choices).choices(&["a;b", "c"]),
        ColumnSpec::new("note", "Note", ColumnType::Text),
        ColumnSpec::new("day", "Day", ColumnType::Date),
    ]
}

fn first_row() -> Vec<Value> {
    vec![
        Value::Decimal(Decimal { mantissa: 1_234_565, scale: 3 }),
        Value::Duration(SPAN),
        Value::Choices(vec![0, 1]),
        Value::text(""),
        Value::Date(19_800),
    ]
}

fn table() -> Table {
    let mut table = Table::new(specs());
    table.push(&first_row()).unwrap();
    table.push(&vec![Value::Null; 5]).unwrap();
    table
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

fn select(view: &Entity<GridView>, cx: &mut VisualTestContext, from: Cell, to: Cell) {
    with(view, cx, |state, cx| {
        state.click(from, false, false, cx);
        state.click(to, true, false, cx);
    });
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

fn row(view: &Entity<GridView>, cx: &mut VisualTestContext, at: usize) -> Vec<Value> {
    with(view, cx, |state, _| state.table().row(at))
}

#[ui::test]
fn typed_and_plain_text_paste_keep_the_duration_and_choice_labels(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    select(&view, cx, Cell { row: 0, column: 0 }, Cell { row: 0, column: 4 });
    keys(cx, "secondary-c");
    let item = cx.update(|_, cx| cx.read_from_clipboard()).expect("copied");
    let carried = item
        .entries
        .iter()
        .any(|entry| matches!(entry, ClipboardEntry::String(string) if string.metadata.is_some()));
    assert!(carried, "the values go beside the text");
    assert!(item.text().unwrap().starts_with("1234.565\t"));

    with(&view, cx, |state, cx| state.click(Cell { row: 1, column: 0 }, false, false, cx));
    keys(cx, "secondary-v");
    assert_eq!(row(&view, cx, 1), first_row(), "a duration, a label with ';' and empty text");

    // Plain text preserves the duration and labels but cannot distinguish empty text from null.
    let text = item.text().unwrap();
    with(&view, cx, |state, cx| {
        state.undo(cx);
        state.click(Cell { row: 1, column: 0 }, false, false, cx);
    });
    assert_eq!(row(&view, cx, 1), vec![Value::Null; 5], "one undo takes the paste back");
    cx.update(|_, cx| cx.write_to_clipboard(ClipboardItem::new_string(text)));
    let seen = refusals(&view, cx);
    keys(cx, "secondary-v");
    assert!(seen.borrow().is_empty(), "{:?}", seen.borrow());
    let mut expected = first_row();
    expected[3] = Value::Null;
    assert_eq!(row(&view, cx, 1), expected);
}

#[ui::test]
fn an_unknown_choice_refuses_the_whole_text_paste(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    let seen = refusals(&view, cx);
    with(&view, cx, |state, cx| {
        state.click(Cell { row: 1, column: 0 }, false, false, cx);
        state.paste_text("1.25\t30\tc;unknown", cx);
    });
    assert_eq!(seen.borrow().len(), 1);
    assert_eq!(row(&view, cx, 1), vec![Value::Null; 5]);
}

#[ui::test]
fn cut_carries_the_values_too(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    select(&view, cx, Cell { row: 0, column: 1 }, Cell { row: 0, column: 1 });
    keys(cx, "secondary-x");
    assert_eq!(row(&view, cx, 0)[1], Value::Null);
    with(&view, cx, |state, cx| state.click(Cell { row: 1, column: 1 }, false, false, cx));
    keys(cx, "secondary-v");
    assert_eq!(row(&view, cx, 1)[1], Value::Duration(SPAN));
}

#[ui::test]
fn a_paste_into_another_grid_fits_its_columns(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    select(&view, cx, Cell { row: 0, column: 0 }, Cell { row: 0, column: 4 });
    let copied = with(&view, cx, |state, cx| state.copy_cells(cx));
    let payload = copied.payload().expect("a payload");
    let other = vec![
        ColumnSpec::new("p", "P", ColumnType::Float),
        ColumnSpec::new("s", "S", ColumnType::Duration),
        ColumnSpec::new("t", "T", ColumnType::Choices).choices(&["C", "A;B"]),
        ColumnSpec::new("n", "N", ColumnType::Text),
        ColumnSpec::new("d", "D", ColumnType::Text),
    ];
    let target = cx.update(|_, cx| cx.new(|cx| GridState::new(Table::new(other), cx)));
    target.update(cx, |state, cx| state.paste(&copied.export.text, Some(&payload), cx));
    let pasted = target.read_with(cx, |state, _| state.table().row(0));
    assert_eq!(
        pasted,
        vec![
            Value::Float(1234.565),
            Value::Duration(SPAN),
            Value::Choices(vec![1, 0]),
            Value::text(""),
            Value::text("2024-03-18"),
        ],
        "a new row, with every value fitted to its column"
    );

    // A payload left beside newer text is passed over.
    target.update(cx, |state, cx| {
        state.click(Cell { row: 0, column: 3 }, false, false, cx);
        state.paste("typed\n", Some(&payload), cx);
    });
    let note = target.read_with(cx, |state, _| state.table().get(0, 3));
    assert_eq!(note, Value::text("typed"));
}

#[ui::test]
fn a_typed_paste_is_checked_and_all_or_nothing(cx: &mut TestAppContext) {
    let (view, cx) = open_table(cx, table());
    select(&view, cx, Cell { row: 0, column: 0 }, Cell { row: 0, column: 1 });
    let copied = with(&view, cx, |state, cx| state.copy_cells(cx));
    let clip = copied.clip.clone().expect("data rows carry values");
    let seen = refusals(&view, cx);

    // A read-only cell in the way refuses the whole paste.
    with(&view, cx, |state, cx| {
        let id = state.row_id(1).unwrap();
        state.set_cell_read_only(id, &ColumnId::new("span"), true);
        state.click(Cell { row: 1, column: 0 }, false, false, cx);
        state.paste_clip(clip.clone(), cx);
    });
    assert_eq!(seen.borrow().last().map(String::as_str), Some("the cell is read-only"));
    assert_eq!(row(&view, cx, 1), vec![Value::Null; 5]);

    // So does a value a column's rule refuses.
    let ruled = vec![
        ColumnSpec::new("p", "Price", ColumnType::Decimal)
            .rule(Rule::AtMost(Value::Decimal(Decimal { mantissa: 1, scale: 0 }))),
        ColumnSpec::new("s", "S", ColumnType::Duration),
    ];
    let mut table = Table::new(ruled);
    table.push(&[Value::Null, Value::Null]).unwrap();
    let target = cx.update(|_, cx| cx.new(|cx| GridState::new(table, cx)));
    target.update(cx, |state, cx| state.paste_clip(clip.clone(), cx));
    let kept = target.read_with(cx, |state, _| state.table().row(0));
    assert_eq!(kept, vec![Value::Null, Value::Null], "nothing of a refused paste lands");

    // One value fills a larger selection, as text does.
    with(&view, cx, |state, cx| {
        let id = state.row_id(1).unwrap();
        state.set_cell_read_only(id, &ColumnId::new("span"), false);
        state.click(Cell { row: 0, column: 1 }, false, false, cx);
    });
    let one = with(&view, cx, |state, cx| state.copy_cells(cx)).clip.unwrap();
    select(&view, cx, Cell { row: 0, column: 1 }, Cell { row: 1, column: 1 });
    with(&view, cx, |state, cx| state.paste_clip(one, cx));
    assert_eq!(row(&view, cx, 1)[1], Value::Duration(SPAN));
}

#[ui::test]
fn a_copied_column_with_empty_cells_pastes_onto_the_same_rows(cx: &mut TestAppContext) {
    let notes = [Value::text("a"), Value::Null, Value::text("b"), Value::Null, Value::text("c")];
    let mut table = Table::new(vec![
        ColumnSpec::new("from", "From", ColumnType::Text),
        ColumnSpec::new("to", "To", ColumnType::Text),
    ]);
    for note in &notes {
        table.push(&[note.clone(), Value::text("old")]).unwrap();
    }
    let (view, cx) = open_table(cx, table);
    select(&view, cx, Cell { row: 0, column: 0 }, Cell { row: 4, column: 0 });
    let copied = with(&view, cx, |state, cx| state.copy_cells(cx));
    assert_eq!(copied.export.text, "a\n\"\"\nb\n\"\"\nc\n");
    assert_eq!(copied.export.rows, 5);

    // As text alone, as another program would hand it back.
    with(&view, cx, |state, cx| {
        state.click(Cell { row: 0, column: 1 }, false, false, cx);
        state.paste_text(&copied.export.text, cx);
    });
    let pasted: Vec<Value> = (0..5).map(|at| row(&view, cx, at)[1].clone()).collect();
    assert_eq!(pasted, notes, "every value on its own row, the empty ones too");
    assert_eq!(with(&view, cx, |state, _| state.table().len()), 5, "no row added");

    // With the typed payload beside the text, the same.
    with(&view, cx, |state, cx| {
        state.undo(cx);
        state.click(Cell { row: 0, column: 1 }, false, false, cx);
    });
    let payload = copied.payload().expect("a payload");
    with(&view, cx, |state, cx| state.paste(&copied.export.text, Some(&payload), cx));
    let pasted: Vec<Value> = (0..5).map(|at| row(&view, cx, at)[1].clone()).collect();
    assert_eq!(pasted, notes);
}
