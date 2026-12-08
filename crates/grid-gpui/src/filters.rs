// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Filter and find on the grid's state: a condition per column from
//! its menu, a filter set as a whole, the facet a menu lists, find
//! with next and previous, and what the status bar says.
//!
//! Everything here is held in the view query or by row and column
//! ID, so it survives sorting, grouping and edits.

use grid_core::{ColumnFilter, ColumnId, Condition, Filter, FilterContext};
use grid_interact::{Cell, Selection};
use grid_query::{Block, Facet, RowStatus, Summary, facet_over, find, row_status, summarize};
use ui::Context;

use crate::state::{GridEvent, GridState};

/// What the status bar shows.
#[derive(Clone, Debug, PartialEq)]
pub struct StatusLine {
    pub rows: RowStatus,
    /// Over the selected cells.
    pub selection: Summary,
}

impl GridState {
    /// The condition a column's menu has set, if any.
    pub fn column_filter(&self, column: &ColumnId) -> Option<&Condition> {
        self.column_filters.iter().find(|f| f.column == *column).map(|f| &f.condition)
    }

    /// Every condition set from column menus, in the order they were
    /// first set.
    pub fn column_filters(&self) -> &[ColumnFilter] {
        &self.column_filters
    }

    /// The filter set as a whole, apart from the column conditions.
    pub fn built_filter(&self) -> Option<&Filter> {
        self.builder.as_ref()
    }

    /// Sets, replaces or (with `None`) clears one column's condition.
    /// A condition the column's type does not offer, or a value of
    /// another type, is refused: the view is left as it was and a
    /// `GridEvent::Refused` says why. So is a relative date
    /// (`Condition::Within`) until the host has said what day it is
    /// with [`GridState::set_filter_context`].
    pub fn set_column_filter(
        &mut self,
        column: &ColumnId,
        condition: Option<Condition>,
        cx: &mut Context<Self>,
    ) -> bool {
        let mut filters = self.column_filters.clone();
        match (filters.iter().position(|f| f.column == *column), condition) {
            (Some(at), Some(condition)) => filters[at].condition = condition,
            (None, Some(condition)) => {
                filters.push(ColumnFilter { column: column.clone(), condition })
            }
            (Some(at), None) => {
                filters.remove(at);
            }
            (None, None) => return true,
        }
        self.refilter(filters, self.builder.clone(), self.filter_context, cx)
    }

    /// Sets the filter a filter builder makes, kept beside the column
    /// conditions; `None` clears it.
    pub fn set_built_filter(&mut self, filter: Option<Filter>, cx: &mut Context<Self>) -> bool {
        self.refilter(self.column_filters.clone(), filter, self.filter_context, cx)
    }

    /// Clears every condition and the built filter.
    pub fn clear_filters(&mut self, cx: &mut Context<Self>) {
        self.refilter(Vec::new(), None, self.filter_context, cx);
    }

    /// Sets the day, zone and week start that relative dates use, and
    /// measures any relative date already set from them. The host
    /// passes them; the grid reads no clock. Until it does, relative
    /// dates are refused.
    pub fn set_filter_context(&mut self, context: FilterContext, cx: &mut Context<Self>) -> bool {
        self.refilter(self.column_filters.clone(), self.builder.clone(), Some(context), cx)
    }

    /// What relative dates are measured from, once the host set it.
    pub fn filter_context(&self) -> Option<FilterContext> {
        self.filter_context
    }

    /// The built filter and the column conditions as one filter, or
    /// why a condition cannot be made.
    fn combined(
        &self,
        filters: &[ColumnFilter],
        builder: Option<&Filter>,
        context: Option<&FilterContext>,
    ) -> Result<Option<Filter>, String> {
        let mut parts: Vec<Filter> = builder.into_iter().cloned().collect();
        for filter in filters {
            let spec = self.table().column_index(&filter.column).map(|i| &self.table().specs()[i]);
            let made = match (spec, context) {
                (None, _) => Err(grid_core::SourceError::UnknownColumn.to_string()),
                (Some(_), None) if matches!(filter.condition, Condition::Within(_)) => {
                    Err("relative dates need today's date from the host".to_string())
                }
                (Some(spec), context) => {
                    let unset = FilterContext { today: 0, utc_offset_minutes: 0, week_start: 0 };
                    filter.to_filter(spec, context.unwrap_or(&unset)).map_err(|e| e.to_string())
                }
            };
            parts.push(made.map_err(|error| format!("{}: {error}", filter.column.as_str()))?);
        }
        Ok(match parts.len() {
            0 => None,
            1 if filters.is_empty() => parts.pop(),
            _ => Some(Filter::All(parts)),
        })
    }

    fn refilter(
        &mut self,
        filters: Vec<ColumnFilter>,
        builder: Option<Filter>,
        context: Option<FilterContext>,
        cx: &mut Context<Self>,
    ) -> bool {
        let filter = match self.combined(&filters, builder.as_ref(), context.as_ref()) {
            Ok(filter) => filter,
            Err(why) => {
                cx.emit(GridEvent::Refused(why));
                return false;
            }
        };
        let mut query = self.query.clone();
        query.filter = filter;
        if let Err(error) = self.source.view(&query) {
            cx.emit(GridEvent::Refused(error.to_string()));
            return false;
        }
        self.column_filters = filters;
        self.builder = builder;
        self.filter_context = context;
        if self.query != query {
            self.query = query;
            self.changed(cx);
        }
        true
    }

    /// The values a shown column's menu lists, with counts over the
    /// rows the built filter, the other columns' conditions and the
    /// search keep: what choosing in this menu would give. The built
    /// filter stays whole, even where it tests this column, since the
    /// menu does not replace it. A needle narrows text and choice
    /// values.
    pub fn facet(&self, column: usize, needle: &str) -> Option<Facet> {
        let id = &self.spec(column)?.id;
        let others: Vec<ColumnFilter> =
            self.column_filters.iter().filter(|f| f.column != *id).cloned().collect();
        let filter =
            self.combined(&others, self.builder.as_ref(), self.filter_context.as_ref()).ok()?;
        facet_over(self.table(), &self.query, filter.as_ref(), id, needle).ok()
    }

    fn shown_ids(&self) -> Vec<ColumnId> {
        let specs = self.table().specs();
        self.columns.iter().filter_map(|index| specs.get(*index).map(|s| s.id.clone())).collect()
    }

    /// Moves the active cell to the next cell, in reading order, whose
    /// text holds `text`, wrapping at the end; `backward` goes to the
    /// previous one. Returns the cell to bring into view and where it
    /// lies among all the matches (from one) and how many there are,
    /// or `None` when no cell holds the text.
    pub fn find_step(
        &mut self,
        text: &str,
        backward: bool,
        cx: &mut Context<Self>,
    ) -> Option<(Cell, usize, usize)> {
        let result = self.result();
        let found = find(self.table(), &result.rows, &self.shown_ids(), text).ok()?;
        let from = self.selection.active;
        let from = Some((from.row, from.column));
        let hit = if backward { found.previous(from) } else { found.next(from) }?.clone();
        let cell = Cell { row: hit.row, column: hit.column_at };
        self.selection = Selection::at(cell);
        self.hold_selection();
        cx.emit(GridEvent::SelectionChanged);
        cx.notify();
        Some((cell, found.ordinal(hit.id, &hit.column).unwrap_or(0), found.matches.len()))
    }

    /// The row counts, the filter state and the figures over the
    /// selected cells.
    pub fn status(&mut self) -> StatusLine {
        let result = self.result();
        let blocks: Vec<Block> = self
            .selection
            .ranges
            .iter()
            .map(|range| {
                let ((top, bottom), (left, right)) = (range.rows(), range.columns());
                (top..=bottom, left..=right)
            })
            .collect();
        let columns = self.shown_ids();
        let selection =
            summarize(self.table(), &result.rows, &columns, &blocks).unwrap_or_default();
        StatusLine { rows: row_status(self.table(), &self.query, &result), selection }
    }
}
