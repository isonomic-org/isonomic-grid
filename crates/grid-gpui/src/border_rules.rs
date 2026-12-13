// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Borders on cells by style rules: when a row passes a filter, the
//! cells of some columns, or all, take borders on the sides given.
//! The rows a rule keeps are worked out once per change of the data
//! and kept by row ID, so a border follows its row through a sort or
//! a filter of the view.

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::Rc;

use grid_core::{ColumnId, Filter, RowId, ViewQuery};
use grid_query::ViewRow;
use ui::App;

use crate::grid_lines::{BorderFn, CellBorders};
use crate::view::GridView;

/// A style rule that borders cells: the cells of `columns` (all when
/// empty) in rows that pass `when` take borders on `sides`.
///
/// ```
/// use grid_core::{ColumnId, Compare, Filter, Value};
/// use grid_gpui::{BorderRule, CellBorders};
///
/// let late = Filter::Is { column: ColumnId::new("days"), compare: Compare::Gt, value: Value::Int(30) };
/// let rule = BorderRule::new(late, CellBorders::new(false, true, false, false))
///     .columns(vec![ColumnId::new("days")]);
/// assert_eq!(rule.columns, vec![ColumnId::new("days")]);
/// ```
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct BorderRule {
    /// The rows whose cells are bordered.
    pub when: Filter,
    /// The columns whose cells are bordered; every column when empty.
    pub columns: Vec<ColumnId>,
    /// The sides bordered.
    pub sides: CellBorders,
}

impl BorderRule {
    /// Borders every cell of the rows that pass `when` on `sides`.
    pub fn new(when: Filter, sides: CellBorders) -> Self {
        Self { when, columns: Vec::new(), sides }
    }

    /// Borders only the cells of these columns.
    pub fn columns(mut self, columns: Vec<ColumnId>) -> Self {
        self.columns = columns;
        self
    }
}

/// The rows each rule keeps, by row ID.
type Kept = Rc<Vec<HashSet<RowId>>>;

/// The rules, and the rows each keeps as last worked out, with the
/// data version they were worked out at.
#[derive(Default)]
pub(crate) struct BorderRules {
    rules: Vec<BorderRule>,
    kept: RefCell<Option<(u64, Kept)>>,
}

impl GridView {
    /// Borders cells by style rules, in place of any set before. A
    /// cell takes the sides of every rule its row passes, and those of
    /// the host's rule from [`GridView::set_cell_borders`] too. A rule
    /// whose filter cannot run (a column not there) borders nothing.
    /// Over a paged source the rules border nothing, as its rows are
    /// not all at hand.
    pub fn set_border_rules(&mut self, rules: Vec<BorderRule>, cx: &mut ui::Context<Self>) {
        self.border_rules = BorderRules { rules, kept: RefCell::new(None) };
        cx.notify();
    }

    /// The style rules that border cells.
    pub fn border_rules(&self) -> &[BorderRule] {
        &self.border_rules.rules
    }

    /// The borders to draw this frame: the host's rule and the style
    /// rules, as one rule over row ID and column ID.
    pub(crate) fn borders_now(&self, cx: &mut App) -> Option<BorderFn> {
        let rules = &self.border_rules.rules;
        if rules.is_empty() {
            return self.borders.clone();
        }
        let kept = self.state.update(cx, |state, _| {
            if state.is_paged() {
                return None;
            }
            let version = state.data_version();
            let mut cached = self.border_rules.kept.borrow_mut();
            if let Some((at, kept)) = cached.as_ref()
                && *at == version
            {
                return Some(kept.clone());
            }
            let kept: Vec<HashSet<RowId>> = (rules.iter())
                .map(|rule| {
                    let query = ViewQuery { filter: Some(rule.when.clone()), ..Default::default() };
                    let Ok(result) = grid_query::execute(state.table(), &query) else {
                        return HashSet::new();
                    };
                    (result.rows.iter())
                        .filter_map(|row| match row {
                            ViewRow::Data { id, .. } => Some(*id),
                            _ => None,
                        })
                        .collect()
                })
                .collect();
            let kept = Rc::new(kept);
            *cached = Some((version, kept.clone()));
            Some(kept)
        });
        let Some(kept) = kept else { return self.borders.clone() };
        let (host, rules) = (self.borders.clone(), rules.clone());
        Some(Rc::new(move |id: RowId, column: &ColumnId| {
            let mut sides = host.as_ref().map(|host| host(id, column)).unwrap_or_default();
            for (rule, rows) in rules.iter().zip(kept.iter()) {
                let here = rule.columns.is_empty() || rule.columns.contains(column);
                if here && rows.contains(&id) {
                    sides.top |= rule.sides.top;
                    sides.bottom |= rule.sides.bottom;
                    sides.left |= rule.sides.left;
                    sides.right |= rule.sides.right;
                }
            }
            sides
        }))
    }
}
