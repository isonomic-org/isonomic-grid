// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Style rules on rows and cells ([`grid_core::StyleRule`]): which rules
//! a row passes is asked of the rows in view only, a row at a time
//! ([`grid_query::RowFilter`]), and kept by row ID for the version of
//! the data, so a change of a value restyles its row in the next frame.
//! Top and bottom counts, and the least and most numbers bars and
//! scales run between, are worked out once per version of the data.

use std::collections::HashMap;
use std::rc::Rc;

use grid_core::{CellStyle, Column, ColumnId, RowId, RuleScope, RuleWhen, StyleRule, StyleToken};
use grid_query::RowFilter;
use ui::{Context, Hsla};

use crate::state::GridState;

/// The most rules a grid takes; more are left out and said as a problem.
pub const MOST_STYLE_RULES: usize = 1_000;

/// How strongly a token's color washes a cell's background or bar.
const WASH: f32 = 0.25;

/// What the rules worked out for one version of the data.
#[derive(Default)]
struct Worked {
    /// The data's version and the rules' when worked out.
    basis: (u64, u64),
    /// The rules each row passes, by index, by row ID.
    passed: HashMap<RowId, Rc<[usize]>>,
    /// The least number a top or bottom rule keeps, by rule index.
    bounds: HashMap<usize, Option<f64>>,
    /// The least and most number of each column a bar or scale reads.
    spans: HashMap<ColumnId, Option<(f64, f64)>>,
}

/// The grid's style rules and what they worked out.
#[derive(Default)]
pub(crate) struct StyleRules {
    rules: Vec<StyleRule>,
    version: u64,
    worked: Worked,
}

/// A cell's style as painted: theme colors, bold, and a bar's color and
/// length from 0 to 1.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(crate) struct Styled {
    pub wash: Option<Hsla>,
    pub ink: Option<Hsla>,
    pub strong: bool,
    pub bar: Option<(Hsla, f32)>,
}

/// The theme's color for a token.
pub(crate) fn token_color(token: StyleToken, colors: &crate::painted::Colors) -> Hsla {
    let [accent, success, warning, danger, info] = colors.tokens;
    match token {
        StyleToken::Accent => accent,
        StyleToken::Success => success,
        StyleToken::Warning => warning,
        StyleToken::Danger => danger,
        StyleToken::Info => info,
        _ => colors.muted,
    }
}

impl GridState {
    /// Styles rows and cells by rules, in place of any set before, in
    /// the order they apply: a later rule's parts are over an earlier
    /// one's. Past [`MOST_STYLE_RULES`] rules are left out. A rule that
    /// names a column the table lacks, or whose filter cannot run,
    /// styles nothing and is said by [`style_rule_problems`](Self::style_rule_problems).
    pub fn set_style_rules(&mut self, mut rules: Vec<StyleRule>, cx: &mut Context<Self>) {
        rules.truncate(MOST_STYLE_RULES);
        self.styles.rules = rules;
        self.styles.version += 1;
        cx.notify();
    }

    /// Puts back saved rules.
    pub(crate) fn restore_style_rules(&mut self, rules: &[StyleRule]) {
        self.styles.rules = rules.iter().take(MOST_STYLE_RULES).cloned().collect();
        self.styles.version += 1;
    }

    /// The style rules, in the order they apply.
    pub fn style_rules(&self) -> &[StyleRule] {
        &self.styles.rules
    }

    /// Each rule that styles nothing, by its place, and why: a column
    /// the table lacks, a filter refused, or a count of the largest or
    /// smallest over a source that does not hold every row.
    pub fn style_rule_problems(&self) -> Vec<(usize, String)> {
        let table = self.table();
        let mut problems = Vec::new();
        for (at, rule) in self.styles.rules.iter().enumerate() {
            let missing =
                rule.named_columns().into_iter().find(|id| table.column_index(id).is_none());
            let problem = match (&rule.when, missing) {
                (_, Some(id)) => Some(format!("no column {}", id.as_str())),
                (RuleWhen::Top { .. } | RuleWhen::Bottom { .. }, _) if self.is_paged() => {
                    Some("needs every row at hand".to_owned())
                }
                (RuleWhen::Filter(filter), None) => {
                    RowFilter::new(table, filter).err().map(|e| e.to_string())
                }
                _ => None,
            };
            problems.extend(problem.map(|problem| (at, problem)));
        }
        problems
    }

    /// The style rules give the cell of a view row and a shown column,
    /// all parts over each other in order; `None` when no rule styles
    /// it. A group row, a row not loaded, and every row of a paged
    /// source take none.
    pub fn cell_style(&mut self, row: usize, column: usize) -> Option<CellStyle> {
        let (style, _) = self.style_of(row, column)?;
        (!style.is_empty()).then_some(style)
    }

    /// The names of the rules that style a cell, said with it.
    pub(crate) fn style_names(&mut self, row: usize, column: usize) -> Vec<String> {
        let Some(id) = self.row_id(row).filter(|_| !self.styles.rules.is_empty()) else {
            return Vec::new();
        };
        let Some(spec) = self.spec(column).map(|spec| spec.id.clone()) else { return Vec::new() };
        let passed = self.passed(id);
        (passed.iter().map(|at| &self.styles.rules[*at]))
            .filter(|rule| styles(rule, &spec) && !rule.name.is_empty())
            .map(|rule| rule.name.clone())
            .collect()
    }

    /// The cell's style in the theme's colors, for painting.
    pub(crate) fn styled(
        &mut self,
        row: usize,
        column: usize,
        colors: &crate::painted::Colors,
    ) -> Option<Styled> {
        if self.styles.rules.is_empty() {
            return None;
        }
        let (style, number) = self.style_of(row, column)?;
        let color = |token| token_color(token, colors);
        let mut styled = Styled {
            wash: style.background.map(|token| color(token).opacity(WASH)),
            ink: style.text.map(color),
            strong: style.strong.unwrap_or(false),
            bar: None,
        };
        let spec = self.spec(column)?.id.clone();
        if let Some(part) = number.and_then(|number| self.share(&spec, number)) {
            if let Some([low, high]) = style.scale {
                let mixed = mix(color(low), color(high), part);
                styled.wash = Some(mixed.opacity(WASH));
            }
            styled.bar = style.bar.map(|token| (color(token).opacity(WASH * 2.0), part));
        }
        (styled != Styled::default()).then_some(styled)
    }

    /// The parts of every rule a cell passes, over each other, and the
    /// cell's number.
    fn style_of(&mut self, row: usize, column: usize) -> Option<(CellStyle, Option<f64>)> {
        if self.styles.rules.is_empty() || self.is_paged() || self.is_group(row) {
            return None;
        }
        let id = self.row_id(row)?;
        let spec = self.spec(column)?.id.clone();
        let passed = self.passed(id);
        let mut style = CellStyle::default();
        for at in passed.iter() {
            let rule = &self.styles.rules[*at];
            if styles(rule, &spec) {
                style = rule.style.over(&style);
            }
        }
        let number = match style.bar.is_some() || style.scale.is_some() {
            true => self
                .cell_value(row, column)
                .and_then(|value| value.as_f64())
                .filter(|n| !n.is_nan()),
            false => None,
        };
        Some((style, number))
    }

    /// Where a number lies between its column's least and most, from 0
    /// to 1; `None` for a column of no numbers.
    fn share(&mut self, column: &ColumnId, number: f64) -> Option<f32> {
        self.work_out();
        let (least, most) = self.styles.worked.spans.get(column).copied().flatten()?;
        if most <= least {
            return Some(1.0);
        }
        Some((((number - least) / (most - least)).clamp(0.0, 1.0)) as f32)
    }

    /// The rules a row passes, by index, asked once per version.
    fn passed(&mut self, id: RowId) -> Rc<[usize]> {
        self.work_out();
        if let Some(passed) = self.styles.worked.passed.get(&id) {
            return passed.clone();
        }
        let table = self.table();
        let Some(at) = table.row_of(id) else { return Rc::from(Vec::new()) };
        let mut passed = Vec::new();
        for (index, rule) in self.styles.rules.iter().enumerate() {
            let missing = rule.named_columns().iter().any(|id| table.column_index(id).is_none());
            if missing {
                continue;
            }
            let pass = match &rule.when {
                RuleWhen::Always => true,
                RuleWhen::Filter(filter) => {
                    RowFilter::new(table, filter).is_ok_and(|test| test.matches(at))
                }
                RuleWhen::Top { column, .. } | RuleWhen::Bottom { column, .. } => {
                    let top = matches!(rule.when, RuleWhen::Top { .. });
                    let bound = self.styles.worked.bounds.get(&index).copied().flatten();
                    let number = number_at(table, column, at);
                    match (bound, number) {
                        (Some(bound), Some(number)) => {
                            if top {
                                number >= bound
                            } else {
                                number <= bound
                            }
                        }
                        _ => false,
                    }
                }
                _ => false,
            };
            if pass {
                passed.push(index);
            }
        }
        let passed: Rc<[usize]> = Rc::from(passed);
        self.styles.worked.passed.insert(id, passed.clone());
        passed
    }

    /// Starts again for a new version of the data or of the rules: the
    /// counts' bounds and the columns' spans are worked out over every
    /// row, the rows' rules as they show.
    fn work_out(&mut self) {
        let basis = (self.data_version(), self.styles.version);
        if self.styles.worked.basis == basis && basis != (0, 0) {
            return;
        }
        let table = self.table();
        let mut worked = Worked { basis, ..Worked::default() };
        for (index, rule) in self.styles.rules.iter().enumerate() {
            if let RuleWhen::Top { column, count } | RuleWhen::Bottom { column, count } = &rule.when
            {
                let top = matches!(rule.when, RuleWhen::Top { .. });
                worked.bounds.insert(index, nth(numbers(table, column), *count, top));
            }
            if rule.style.bar.is_some() || rule.style.scale.is_some() {
                let columns = match rule.columns.is_empty() {
                    true => table.specs().iter().map(|spec| spec.id.clone()).collect(),
                    false => rule.columns.clone(),
                };
                for column in columns {
                    worked.spans.entry(column.clone()).or_insert_with(|| {
                        let numbers = numbers(table, &column);
                        let least = numbers.iter().copied().reduce(f64::min)?;
                        Some((least, numbers.iter().copied().reduce(f64::max)?))
                    });
                }
            }
        }
        self.styles.worked = worked;
    }
}

/// Whether a rule styles a column's cells in a row that passes.
fn styles(rule: &StyleRule, column: &ColumnId) -> bool {
    match rule.scope {
        RuleScope::Row => true,
        _ => rule.columns.is_empty() || rule.columns.contains(column),
    }
}

/// A row's number in a column, not a number left out.
fn number_at(table: &grid_core::Table, column: &ColumnId, row: usize) -> Option<f64> {
    let index = table.column_index(column)?;
    let (spec, data) = table.column(index)?;
    data.get(spec.ty, row).as_f64().filter(|number| !number.is_nan())
}

/// Every number of a column, nulls and not-a-number left out.
fn numbers(table: &grid_core::Table, column: &ColumnId) -> Vec<f64> {
    let Some((spec, data)) = table.column_index(column).and_then(|at| table.column(at)) else {
        return Vec::new();
    };
    match data {
        Column::Int(..) | Column::Float(..) => (0..table.len())
            .filter_map(|row| data.get(spec.ty, row).as_f64())
            .filter(|number| !number.is_nan())
            .collect(),
        _ => Vec::new(),
    }
}

/// The `count`th largest number (or smallest), the bound a top or
/// bottom count keeps from; `None` for no numbers or a count of none.
fn nth(mut numbers: Vec<f64>, count: usize, top: bool) -> Option<f64> {
    if count == 0 || numbers.is_empty() {
        return None;
    }
    let at = count.min(numbers.len()) - 1;
    let order = |a: &f64, b: &f64| if top { b.total_cmp(a) } else { a.total_cmp(b) };
    let (_, nth, _) = numbers.select_nth_unstable_by(at, order);
    Some(*nth)
}

/// A color part way from one to another.
fn mix(from: Hsla, to: Hsla, part: f32) -> Hsla {
    let part = part.clamp(0.0, 1.0);
    let (a, b) = (from.to_rgb(), to.to_rgb());
    let lerp = |x: f32, y: f32| x + (y - x) * part;
    ui::Rgba { r: lerp(a.r, b.r), g: lerp(a.g, b.g), b: lerp(a.b, b.b), a: lerp(a.a, b.a) }.into()
}
