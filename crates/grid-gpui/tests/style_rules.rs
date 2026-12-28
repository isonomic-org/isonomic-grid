// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Style rules on rows and cells and conditional formatting: a rule's
//! filter decides the rows as the query's filter does, later rules win
//! per part, the style follows an edit and its undo, top and bottom
//! counts, bars and scales, rule names said with the cells, problems
//! said, and the rules saved with the view.

extern crate ui as gpui;

mod common;

use common::{keys, open_table, settle};
use grid_core::{
    CellStyle, ColumnId, ColumnSpec, ColumnType, Compare, Filter, StyleRule, StyleToken, Table,
    Value,
};
use grid_gpui::{GridView, MOST_STYLE_RULES};
use ui::{Entity, VisualTestContext};

/// Amounts 50, 150, null, 90, 300.
fn amounts() -> Table {
    let specs = vec![
        ColumnSpec::new("name", "Name", ColumnType::Text),
        ColumnSpec::new("amount", "Amount", ColumnType::Int),
    ];
    let mut table = Table::new(specs);
    for (at, amount) in [Some(50), Some(150), None, Some(90), Some(300)].into_iter().enumerate() {
        let amount = amount.map_or(Value::Null, Value::Int);
        table.push(&[Value::text(&format!("row {at}")), amount]).unwrap();
    }
    table
}

fn over(at: i64) -> Filter {
    Filter::Is { column: ColumnId::new("amount"), compare: Compare::Gt, value: Value::Int(at) }
}

fn rules(view: &Entity<GridView>, cx: &mut VisualTestContext, rules: Vec<StyleRule>) {
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.set_style_rules(rules, cx)));
    settle(cx);
}

fn style(
    view: &Entity<GridView>,
    cx: &mut VisualTestContext,
    row: usize,
    column: usize,
) -> Option<CellStyle> {
    view.update(cx, |view, cx| view.state().update(cx, |s, _| s.cell_style(row, column)))
}

fn danger() -> CellStyle {
    CellStyle::background(StyleToken::Danger)
}

#[ui::test]
fn a_rule_styles_only_the_rows_its_filter_keeps(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open_table(cx, amounts());
    let plain = view.read_with(cx, |view, _| view.drawn_wash(1, 0));
    rules(&view, cx, vec![StyleRule::new("Big", over(100), danger())]);
    let styled: Vec<bool> = (0..5).map(|row| style(&view, cx, row, 0).is_some()).collect();
    // 150 and 300 pass; 50, 90 and the null do not.
    assert_eq!(styled, [false, true, false, false, true]);
    assert_eq!(style(&view, cx, 1, 1), Some(danger()), "a row rule styles every cell");
    // The cell is drawn on the danger color's wash.
    assert_ne!(view.read_with(cx, |view, _| view.drawn_wash(1, 0)), plain);
}

#[ui::test]
fn later_rules_win_part_by_part(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open_table(cx, amounts());
    let first = CellStyle::background(StyleToken::Warning).strong();
    let second = CellStyle::background(StyleToken::Success);
    rules(
        &view,
        cx,
        vec![StyleRule::new("A", over(100), first), StyleRule::new("B", over(200), second)],
    );
    let top = style(&view, cx, 4, 0).unwrap();
    assert_eq!(top.background, Some(StyleToken::Success), "the later background");
    assert_eq!(top.strong, Some(true), "the earlier weight stays");
    assert_eq!(style(&view, cx, 1, 0).unwrap().background, Some(StyleToken::Warning));
}

#[ui::test]
fn a_cell_rule_styles_only_its_columns(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open_table(cx, amounts());
    rules(&view, cx, vec![StyleRule::above("amount", Value::Int(100), danger())]);
    assert_eq!(style(&view, cx, 1, 1), Some(danger()));
    assert_eq!(style(&view, cx, 1, 0), None);
}

#[ui::test]
fn an_edit_restyles_its_row_and_undo_takes_it_back(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open_table(cx, amounts());
    rules(&view, cx, vec![StyleRule::new("Big", over(100), danger())]);
    assert!(style(&view, cx, 0, 0).is_none());
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| s.set_cell_text(0, 1, "500", cx)))
        .unwrap();
    settle(cx);
    assert!(style(&view, cx, 0, 0).is_some(), "styled in the next frame");
    keys(cx, "secondary-z");
    assert!(style(&view, cx, 0, 0).is_none(), "undo takes the style away");
}

#[ui::test]
fn top_and_bottom_counts_bars_and_scales(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open_table(cx, amounts());
    let mark = CellStyle::text(StyleToken::Success);
    rules(
        &view,
        cx,
        vec![StyleRule::top("amount", 2, mark.clone()), StyleRule::bottom("amount", 1, danger())],
    );
    let top: Vec<bool> =
        (0..5).map(|row| style(&view, cx, row, 1).is_some_and(|s| s.text.is_some())).collect();
    assert_eq!(top, [false, true, false, false, true], "150 and 300");
    assert_eq!(style(&view, cx, 0, 1).and_then(|s| s.background), Some(StyleToken::Danger), "50");
    // Bars and a scale over the numbers; the null has neither.
    rules(
        &view,
        cx,
        vec![
            StyleRule::bars("amount", StyleToken::Info),
            StyleRule::scale("amount", StyleToken::Success, StyleToken::Danger),
        ],
    );
    let wash = |row| view.read_with(cx, |view, _| view.drawn_wash(row, 1));
    let (low, high) = (wash(0), wash(4));
    assert!(low.is_some() && high.is_some() && low != high, "{low:?} {high:?}");
}

#[ui::test]
fn a_rule_on_a_column_not_there_styles_nothing_and_is_said(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open_table(cx, amounts());
    let gone =
        Filter::Is { column: ColumnId::new("gone"), compare: Compare::Eq, value: Value::Int(1) };
    let mut deep = over(1);
    for _ in 0..17 {
        deep = Filter::Not(Box::new(deep));
    }
    rules(
        &view,
        cx,
        vec![
            StyleRule::new("Gone", gone, danger()),
            StyleRule::new("Deep", deep, danger()),
            StyleRule::new("Big", over(100), danger()),
        ],
    );
    let problems = view.read_with(cx, |view, cx| view.state().read(cx).style_rule_problems());
    assert_eq!(problems.iter().map(|(at, _)| *at).collect::<Vec<_>>(), [0, 1]);
    assert!(problems[0].1.contains("gone"), "{problems:?}");
    assert!(style(&view, cx, 1, 0).is_some(), "the good rule still styles");
    // Past the most, rules are left out.
    let many = vec![StyleRule::new("Big", over(100), danger()); MOST_STYLE_RULES + 5];
    rules(&view, cx, many);
    assert_eq!(
        view.read_with(cx, |view, cx| view.state().read(cx).style_rules().len()),
        MOST_STYLE_RULES
    );
    assert!(style(&view, cx, 4, 0).is_some());
}

#[ui::test]
fn a_rules_name_is_said_with_the_cells_it_styles(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open_table(cx, amounts());
    view.update(cx, |view, cx| view.describe_for_assistive_technology(true, cx));
    rules(&view, cx, vec![StyleRule::new("Over budget", over(100), danger())]);
    settle(cx);
    let nodes = view.read_with(cx, |view, _| view.accessible_nodes());
    let said = |row| {
        nodes
            .iter()
            .find(|node| node.row == Some(row) && node.column == 1)
            .map(|node| node.description.clone())
    };
    assert_eq!(said(1).as_deref(), Some("Over budget"));
    assert_eq!(said(0).as_deref(), Some(""));
}

#[ui::test]
fn rules_save_with_the_view(cx: &mut gpui::TestAppContext) {
    let (view, cx) = open_table(cx, amounts());
    rules(&view, cx, vec![StyleRule::new("Big", over(100), danger().strong())]);
    let saved = view.update(cx, |view, cx| view.state().update(cx, |s, _| s.view_state()));
    assert_eq!(saved.style_rules.len(), 1);
    rules(&view, cx, Vec::new());
    assert!(style(&view, cx, 1, 0).is_none());
    view.update(cx, |view, cx| view.state().update(cx, |s, cx| _ = s.set_view_state(&saved, cx)));
    settle(cx);
    assert_eq!(style(&view, cx, 1, 0), Some(danger().strong()));
}
