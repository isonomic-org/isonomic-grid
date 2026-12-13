// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Number formats in a headless window: cells show the column's
//! format; the editor, a copy and a plain export keep the plain text.

extern crate ui as gpui;

mod common;

use common::{click, keys, settle, text};
use grid_core::limits::{MAX_EXPORT_ROWS, MAX_PAINTED_CHARS, MAX_PASTE_BYTES};
use grid_core::{ColumnId, ColumnSpec, ColumnType, Decimal, Format, Table, Value, ViewQuery};
use grid_formats::ExportOptions;
use grid_gpui::{GridEvent, GridState, GridView};
use ui::{AppContext as _, Entity, Modifiers, TestAppContext, VisualTestContext};

fn open(cx: &mut TestAppContext) -> (Entity<GridView>, &mut VisualTestContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let (view, cx) = cx.add_window_view(|window, cx| {
        let specs = vec![
            ColumnSpec::new("item", "Item", ColumnType::Text),
            ColumnSpec::new("price", "Price", ColumnType::Decimal)
                .format(Format::Currency { symbol: "$".to_owned(), decimals: 2 }),
            ColumnSpec::new("share", "Share", ColumnType::Float)
                .format(Format::Percent { decimals: 1 }),
            ColumnSpec::new("count", "Count", ColumnType::Int)
                .format(Format::Number { decimals: 0, grouped: true }),
        ];
        let mut table = Table::new(specs);
        let price = |mantissa| Value::Decimal(Decimal { mantissa, scale: 3 });
        let rows = [
            [
                Value::text("desk, oak"),
                price(1_234_565),
                Value::Float(0.125),
                Value::Int(1_200_000),
            ],
            [Value::text("lamp"), price(-500), Value::Float(1.0), Value::Int(-1_000)],
            [Value::text("chair"), Value::Null, Value::Float(f64::NAN), Value::Null],
        ];
        for row in &rows {
            table.push(row).unwrap();
        }
        let state = cx.new(|cx| GridState::new(table, cx));
        let view = GridView::new(state, cx);
        window.focus(&ui::Focusable::focus_handle(&view, cx), cx);
        view
    });
    settle(cx);
    (view, cx)
}

#[ui::test]
fn cells_show_the_format_and_are_drawn_with_it(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let shown: Vec<Vec<String>> =
        (0..3).map(|row| (1..4).map(|column| text(&view, cx, row, column)).collect()).collect();
    assert_eq!(shown[0], ["$1,234.57", "12.5%", "1,200,000"]);
    assert_eq!(shown[1], ["-$0.50", "100.0%", "-1,000"]);
    assert_eq!(shown[2], ["", "NaN", ""]);
    let drawn = view.update(cx, |view, cx| view.drawn_text(0, 1, cx));
    assert_eq!(drawn.as_deref(), Some("$1,234.57"));
}

#[ui::test]
fn the_editor_and_a_copy_keep_the_plain_text(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    click(&view, cx, 0, 1, Modifiers::none());
    let editing = view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.begin_edit(None, cx);
            state.editing().map(|editing| editing.text().to_owned())
        })
    });
    assert_eq!(editing.as_deref(), Some("1234.565"));
    keys(cx, "escape");

    click(&view, cx, 0, 0, Modifiers::none());
    click(&view, cx, 1, 3, Modifiers::shift());
    let copied = view.update(cx, |view, cx| view.state().update(cx, |state, _| state.copy_text()));
    assert_eq!(copied, "desk, oak\t1234.565\t0.125\t1200000\nlamp\t-0.500\t1\t-1000\n");

    // What was copied pastes back to the same values.
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.paste_text(&copied, cx));
    });
    settle(cx);
    assert_eq!(text(&view, cx, 0, 1), "$1,234.57");
    assert_eq!(text(&view, cx, 1, 3), "-1,000");
}

#[ui::test]
fn export_writes_the_rows_and_columns_shown_in_their_order(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let export = |view: &Entity<GridView>, cx: &mut VisualTestContext, options| {
        view.update(cx, |view, cx| view.state().update(cx, |state, _| state.export_text(options)))
    };
    let plain = export(&view, cx, ExportOptions::file());
    assert_eq!(
        plain.text,
        "Item,Price,Share,Count\n\"desk, oak\",1234.565,0.125,1200000\nlamp,-0.500,1,-1000\nchair,,NaN,\n"
    );
    assert_eq!((plain.rows, plain.truncated), (3, false));

    // Sorted, with a column hidden and one moved, as shown.
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            state.sort_by(3, cx);
            state.hide_column(2, cx);
            state.move_column(2, 0, cx);
        });
    });
    settle(cx);
    let options = ExportOptions { formatted: true, ..ExportOptions::file() };
    let shown = export(&view, cx, options);
    assert_eq!(
        shown.text,
        "Count,Item,Price\n\"-1,000\",lamp,-$0.50\n\"1,200,000\",\"desk, oak\",\"$1,234.57\"\n,chair,\n"
    );

    // Grouped, group rows are left out and their rows stay in order.
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| {
            let query =
                ViewQuery { group_by: vec![ColumnId::new("item")], ..state.query().clone() };
            state.set_query(query, cx);
        });
    });
    settle(cx);
    let headless = ExportOptions { headers: false, delimiter: ';', formatted: false };
    let grouped = export(&view, cx, headless);
    assert_eq!(grouped.text, ";chair;\n1200000;desk, oak;1234.565\n-1000;lamp;-0.500\n");
    assert_eq!(grouped.rows, 3);
}

#[ui::test]
fn long_text_is_cut_where_it_is_shown_and_whole_where_it_is_copied(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    let long = "é".repeat(MAX_PAINTED_CHARS + 10);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.set_cell_text(0, 0, &long, cx)).unwrap();
    });
    settle(cx);
    let shown = text(&view, cx, 0, 0);
    assert_eq!(shown.chars().count(), MAX_PAINTED_CHARS + 1);
    assert!(shown.ends_with('…'));
    let exact = "é".repeat(MAX_PAINTED_CHARS);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.set_cell_text(1, 0, &exact, cx)).unwrap();
    });
    settle(cx);
    assert_eq!(text(&view, cx, 1, 0), exact);
    click(&view, cx, 0, 0, Modifiers::none());
    let copied = view.update(cx, |view, cx| view.state().update(cx, |state, _| state.copy_text()));
    assert_eq!(copied.trim_end(), long);
}

#[ui::test]
fn a_paste_over_the_size_limit_changes_nothing(cx: &mut TestAppContext) {
    let (view, cx) = open(cx);
    click(&view, cx, 0, 0, Modifiers::none());
    let huge = "x\n".repeat(MAX_PASTE_BYTES / 2 + 1);
    view.update(cx, |view, cx| {
        view.state().update(cx, |state, cx| state.paste_text(&huge, cx));
    });
    settle(cx);
    let rows = view.update(cx, |view, cx| view.state().update(cx, |state, _| state.row_count()));
    assert_eq!(rows, 3);
    assert_eq!(text(&view, cx, 0, 0), "desk, oak");
}

#[ui::test]
fn a_copy_stops_at_the_row_limit_and_says_so(cx: &mut TestAppContext) {
    cx.update(|cx| {
        ui::init(cx);
        grid_gpui::init(cx);
    });
    let mut table = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
    for _ in 0..=MAX_EXPORT_ROWS {
        table.push(&[Value::Int(7)]).unwrap();
    }
    let notices = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let seen = notices.clone();
    let (view, cx) = cx.add_window_view(|window, cx| {
        let state = cx.new(|cx| GridState::new(table, cx));
        cx.subscribe(&state, move |_, _, event: &GridEvent, _| {
            if let GridEvent::Notice(notice) = event {
                seen.borrow_mut().push(notice.clone());
            }
        })
        .detach();
        let view = GridView::new(state, cx);
        window.focus(&ui::Focusable::focus_handle(&view, cx), cx);
        view
    });
    settle(cx);
    let copy = |cx: &mut VisualTestContext| {
        view.update(cx, |view, cx| view.state().update(cx, |state, cx| state.copy(cx)))
    };

    // A selection within the limit is copied whole, with no notice.
    click(&view, cx, 0, 0, Modifiers::none());
    click(&view, cx, 2, 0, Modifiers::shift());
    let small = copy(cx);
    assert_eq!((small.text.as_str(), small.rows, small.truncated), ("7\n7\n7\n", 3, false));
    assert!(notices.borrow().is_empty());

    // Every row is one past the limit: the last is left out and reported.
    keys(cx, "secondary-a");
    let all = copy(cx);
    assert_eq!((all.rows, all.truncated), (MAX_EXPORT_ROWS, true));
    assert_eq!(all.text.len(), 2 * MAX_EXPORT_ROWS);
    assert_eq!(*notices.borrow(), [format!("only the first {MAX_EXPORT_ROWS} rows were copied")]);
}

#[test]
fn a_duration_column_totals_show_as_its_cells_do() {
    use grid_core::{Aggregate, AggregateFn};
    use grid_formats::display_value;
    use grid_query::{ViewRow, execute};
    let specs = vec![
        ColumnSpec::new("team", "Team", ColumnType::Text),
        ColumnSpec::new("took", "Took", ColumnType::Duration),
    ];
    let mut table = Table::new(specs.clone());
    for micros in [1_000_000, 2_000_000] {
        table.push(&[Value::text("core"), Value::Duration(micros)]).unwrap();
    }
    let query = ViewQuery {
        group_by: vec![ColumnId::new("team")],
        aggregates: [AggregateFn::Sum, AggregateFn::Average]
            .map(|function| Aggregate { column: ColumnId::new("took"), function })
            .to_vec(),
        ..ViewQuery::default()
    };
    let result = execute(&table, &query).unwrap();
    let Some(ViewRow::Group { aggregates, .. }) = result.rows.first() else { panic!("no group") };
    let shown: Vec<String> =
        aggregates.iter().map(|value| display_value(value, &specs[1])).collect();
    // On a clock, as the cells show them; not microseconds.
    assert_eq!(shown, ["0:00:03", "0:00:01.5"]);
    let totals: Vec<String> =
        result.totals.iter().map(|value| display_value(value, &specs[1])).collect();
    assert_eq!(totals, ["0:00:03", "0:00:01.5"]);
}
