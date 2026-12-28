// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Style rules: when a row passes a test, its cells, or some of them,
//! take a style named by theme tokens. Conditional formatting is rules
//! made by the presets here. Rules are plain data and save with a view.

use serde::{Deserialize, Serialize};

use crate::{ColumnId, Compare, Filter, Value};

/// A color of the theme a style names; never a raw color.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum StyleToken {
    /// The theme's accent.
    Accent,
    /// Good news.
    Success,
    /// Needs a look.
    Warning,
    /// Bad news.
    Danger,
    /// For information.
    Info,
    /// Quiet: the muted text color.
    Muted,
}

/// What a rule sets on the cells it styles. Each part left `None` keeps
/// what an earlier rule, or the grid, gave.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[non_exhaustive]
pub struct CellStyle {
    /// Behind the cell: a wash of the token's color.
    pub background: Option<StyleToken>,
    /// The cell's text color.
    pub text: Option<StyleToken>,
    /// Bold text.
    pub strong: Option<bool>,
    /// A data bar: a bar in the token's color under the text, as long as
    /// the cell's number is far between the column's least and most.
    pub bar: Option<StyleToken>,
    /// A color scale: behind the cell, a wash from the first token's
    /// color at the column's least number to the second's at its most.
    pub scale: Option<[StyleToken; 2]>,
}

impl CellStyle {
    /// A wash of a token's color behind the cell.
    pub fn background(token: StyleToken) -> Self {
        Self { background: Some(token), ..Self::default() }
    }

    /// Text in a token's color.
    pub fn text(token: StyleToken) -> Self {
        Self { text: Some(token), ..Self::default() }
    }

    /// The same style with bold text.
    pub fn strong(mut self) -> Self {
        self.strong = Some(true);
        self
    }

    /// Each part this style sets, over `under`.
    pub fn over(&self, under: &CellStyle) -> CellStyle {
        CellStyle {
            background: self.background.or(under.background),
            text: self.text.or(under.text),
            strong: self.strong.or(under.strong),
            bar: self.bar.or(under.bar),
            scale: self.scale.or(under.scale),
        }
    }

    /// Whether the style sets nothing.
    pub fn is_empty(&self) -> bool {
        *self == CellStyle::default()
    }
}

/// Which cells a rule styles in a row that passes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum RuleScope {
    /// Every cell of the row.
    #[default]
    Row,
    /// The cells of the rule's columns; every cell when it names none.
    Cells,
}

/// The rows a rule styles.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum RuleWhen {
    /// Every row.
    Always,
    /// The rows a filter keeps, by the query's own filter semantics: a
    /// comparison on a null cell is false.
    Filter(Filter),
    /// The rows with one of the `count` largest numbers of a column, by
    /// the least of them; nulls and not-a-number never count. Worked
    /// out over every row, so a source that does not hold every row
    /// refuses it.
    Top {
        /// The column of numbers.
        column: ColumnId,
        /// How many of the largest.
        count: usize,
    },
    /// The same for the smallest numbers.
    Bottom {
        /// The column of numbers.
        column: ColumnId,
        /// How many of the smallest.
        count: usize,
    },
}

/// A rule: when a row passes `when`, the cells `scope` and `columns`
/// say take `style`. Rules apply in order; a later rule's parts are
/// over an earlier one's. `name`, when not empty, is said with the
/// cells it styles, so a style is never the only sign.
///
/// ```
/// use grid_core::{CellStyle, StyleRule, StyleToken, Value};
///
/// let big = StyleRule::above("amount", Value::Int(100), CellStyle::background(StyleToken::Danger));
/// assert_eq!(big.columns, vec![grid_core::ColumnId::new("amount")]);
/// assert_eq!(big.name, "Above 100");
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub struct StyleRule {
    /// What the rule is called; said with the cells it styles.
    #[serde(default)]
    pub name: String,
    /// Which cells of a passing row it styles.
    #[serde(default)]
    pub scope: RuleScope,
    /// The columns it styles, and for bars and scales the columns whose
    /// numbers set them; every column when empty.
    #[serde(default)]
    pub columns: Vec<ColumnId>,
    /// The rows it styles.
    pub when: RuleWhen,
    /// What it sets.
    pub style: CellStyle,
}

impl StyleRule {
    /// Every cell of the rows `when` keeps takes `style`.
    pub fn new(name: &str, when: Filter, style: CellStyle) -> Self {
        let when = RuleWhen::Filter(when);
        Self { name: name.to_owned(), scope: RuleScope::Row, columns: Vec::new(), when, style }
    }

    /// Only the cells of these columns.
    pub fn cells(mut self, columns: Vec<ColumnId>) -> Self {
        self.scope = RuleScope::Cells;
        self.columns = columns;
        self
    }

    fn compared(
        column: &str,
        compare: Compare,
        value: Value,
        name: String,
        style: CellStyle,
    ) -> Self {
        let id = ColumnId::new(column);
        let when = Filter::Is { column: id.clone(), compare, value };
        Self::new(&name, when, style).cells(vec![id])
    }

    /// A column's cells whose value is above `value`.
    pub fn above(column: &str, value: Value, style: CellStyle) -> Self {
        let name = format!("Above {}", value_text(&value));
        Self::compared(column, Compare::Gt, value, name, style)
    }

    /// A column's cells whose value is below `value`.
    pub fn below(column: &str, value: Value, style: CellStyle) -> Self {
        let name = format!("Below {}", value_text(&value));
        Self::compared(column, Compare::Lt, value, name, style)
    }

    /// A column's cells holding one of its `count` largest numbers.
    pub fn top(column: &str, count: usize, style: CellStyle) -> Self {
        let id = ColumnId::new(column);
        let when = RuleWhen::Top { column: id.clone(), count };
        let name = format!("Top {count}");
        Self { name, scope: RuleScope::Cells, columns: vec![id], when, style }
    }

    /// A column's cells holding one of its `count` smallest numbers.
    pub fn bottom(column: &str, count: usize, style: CellStyle) -> Self {
        let id = ColumnId::new(column);
        let when = RuleWhen::Bottom { column: id.clone(), count };
        let name = format!("Bottom {count}");
        Self { name, scope: RuleScope::Cells, columns: vec![id], when, style }
    }

    /// Data bars over a column's numbers, in a token's color.
    pub fn bars(column: &str, token: StyleToken) -> Self {
        let style = CellStyle { bar: Some(token), ..CellStyle::default() };
        let (columns, when) = (vec![ColumnId::new(column)], RuleWhen::Always);
        Self { name: String::new(), scope: RuleScope::Cells, columns, when, style }
    }

    /// A color scale over a column's numbers, from `low` to `high`.
    pub fn scale(column: &str, low: StyleToken, high: StyleToken) -> Self {
        let style = CellStyle { scale: Some([low, high]), ..CellStyle::default() };
        let (columns, when) = (vec![ColumnId::new(column)], RuleWhen::Always);
        Self { name: String::new(), scope: RuleScope::Cells, columns, when, style }
    }

    /// The columns the rule names: its own and its test's.
    pub fn named_columns(&self) -> Vec<ColumnId> {
        let mut named = self.columns.clone();
        match &self.when {
            RuleWhen::Filter(filter) => filter.columns(&mut named),
            RuleWhen::Top { column, .. } | RuleWhen::Bottom { column, .. } => {
                named.push(column.clone())
            }
            RuleWhen::Always => {}
        }
        named
    }
}

fn value_text(value: &Value) -> String {
    match value {
        Value::Int(n) => n.to_string(),
        Value::Float(n) => n.to_string(),
        Value::Text(text) => format!("\"{text}\""),
        other => format!("{other:?}"),
    }
}
