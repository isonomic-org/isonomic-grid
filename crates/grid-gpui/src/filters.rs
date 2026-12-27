// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Filter and find on the grid's state: a condition per column from
//! its menu, a filter set as a whole, the facet a menu lists, find
//! with next and previous, and what the status bar says.
//!
//! Everything here is held in the view query or by row and column
//! ID, so it survives sorting, grouping and edits.

use grid_core::{
    ColumnFilter, ColumnId, Condition, Filter, FilterContext, FilterTree, FindStep, SourceError,
};
use grid_interact::{Cell, Selection};
use grid_query::{Block, Facet, RowStatus, Summary, facet_over, find, row_status, summarize};
use ui::Context;

use crate::state::{GridEvent, GridState};

/// Which match a find moves to.
enum Step {
    Next,
    Previous,
    /// The first at or after the active cell.
    Here,
}

/// A column's filter as its menu shows it: a section for a condition
/// and one for a value list, each set or not.
#[derive(Clone, Debug, Default, PartialEq)]
#[non_exhaustive]
pub struct ColumnSections {
    /// The condition, any kind but a checklist.
    pub condition: Option<Condition>,
    /// The value list, `InSet` or `NotInSet`.
    pub values: Option<Condition>,
}

impl ColumnSections {
    /// Whether both sections are set.
    pub fn both(&self) -> bool {
        self.condition.is_some() && self.values.is_some()
    }
}

/// Which section of a column's filter a condition goes in.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Section {
    Condition,
    Values,
}

impl Section {
    fn of(condition: &Condition) -> Self {
        match condition {
            Condition::InSet(_) | Condition::NotInSet(_) => Self::Values,
            _ => Self::Condition,
        }
    }
}

/// What the status bar shows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct StatusLine {
    /// How many rows are shown, and of how many.
    pub rows: RowStatus,
    /// Over the selected cells.
    pub selection: Summary,
}

impl GridState {
    /// The condition a column's menu has set, if any: with two
    /// sections set, the one set first.
    pub fn column_filter(&self, column: &ColumnId) -> Option<&Condition> {
        self.column_filters.iter().find(|f| f.column == *column).map(|f| &f.condition)
    }

    /// A column's two sections: its condition (any kind but a
    /// checklist) and its value list (`InSet` or `NotInSet`), each if
    /// set. A column may hold both; they join as
    /// [`column_matches_any`](Self::column_matches_any) says.
    pub fn column_sections(&self, column: &ColumnId) -> ColumnSections {
        let mut sections = ColumnSections::default();
        for filter in self.column_filters.iter().filter(|f| f.column == *column) {
            match Section::of(&filter.condition) {
                Section::Values => sections.values = Some(filter.condition.clone()),
                Section::Condition => sections.condition = Some(filter.condition.clone()),
            }
        }
        sections
    }

    /// Sets, replaces or (with `None`) clears one section of a column's
    /// filter, leaving the other section as it is: the condition, or
    /// with `values` the value list. A condition of the other section's
    /// kind is refused, as is one the column's type does not offer.
    pub fn try_column_section(
        &mut self,
        column: &ColumnId,
        values: bool,
        condition: Option<Condition>,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let section = if values { Section::Values } else { Section::Condition };
        if condition.as_ref().is_some_and(|condition| Section::of(condition) != section) {
            let why = match section {
                Section::Values => "a value list takes only a checklist",
                Section::Condition => "a checklist goes in the value list",
            };
            cx.emit(GridEvent::Refused(why.to_owned()));
            return Err(why.to_owned());
        }
        let mut filters = self.column_filters.clone();
        let at = filters
            .iter()
            .position(|f| f.column == *column && Section::of(&f.condition) == section);
        match (at, condition) {
            (Some(at), Some(condition)) => filters[at].condition = condition,
            (None, Some(condition)) => {
                filters.push(ColumnFilter { column: column.clone(), condition })
            }
            (Some(at), None) => {
                filters.remove(at);
            }
            (None, None) if section == Section::Values => return Ok(()),
            (None, None) => {}
        }
        // A condition, or none, takes the place of a text test.
        let builder = match section {
            Section::Condition => self.builder_without_text(column),
            Section::Values => self.builder.clone(),
        };
        self.refilter(filters, builder, self.filter_context, cx)
    }

    /// Whether a column's two sections keep rows either keeps ("Match
    /// any") rather than rows both keep ("Match all", the default).
    pub fn column_matches_any(&self, column: &ColumnId) -> bool {
        self.column_any.contains(column)
    }

    /// Joins a column's two sections by "any" or by "all". The rows are
    /// worked out again once, and only when both sections are set and
    /// the join changes.
    pub fn set_column_matches_any(&mut self, column: &ColumnId, any: bool, cx: &mut Context<Self>) {
        if self.column_matches_any(column) == any {
            return;
        }
        let (before, step) = (self.column_any.clone(), self.filter_step());
        if any {
            self.column_any.push(column.clone());
        } else {
            self.column_any.retain(|id| id != column);
        }
        let filters = self.column_filters.clone();
        match self.refilter(filters, self.builder.clone(), self.filter_context, cx) {
            Ok(()) => self.note_filter_step(step),
            Err(_) => self.column_any = before,
        }
    }

    /// Every condition set from column menus, in the order they were
    /// first set.
    pub fn column_filters(&self) -> &[ColumnFilter] {
        &self.column_filters
    }

    /// The filter set as a whole, apart from the column conditions,
    /// with its relative dates measured from today's context. `Ok(None)`
    /// when there is none or it keeps every row. An error says why the
    /// tree does not build over the table as it is now; the setters
    /// refuse such a tree, so it is not expected, but it is never taken
    /// for a filter that keeps every row.
    pub fn built_filter(&self) -> Result<Option<Filter>, SourceError> {
        match &self.builder {
            Some(tree) => tree.to_filter(self.table().specs(), self.filter_context.as_ref()),
            None => Ok(None),
        }
    }

    /// The filter builder's tree, as last set.
    pub fn filter_tree(&self) -> Option<&FilterTree> {
        self.builder.as_ref()
    }

    /// Sets, replaces or (with `None`) clears one column's condition,
    /// both its sections giving way to it. A condition the column's type does not offer, or a value of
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
        self.try_column_filter(column, condition, cx).is_ok()
    }

    /// [`GridState::set_column_filter`], saying why when it refuses.
    pub fn try_column_filter(
        &mut self,
        column: &ColumnId,
        condition: Option<Condition>,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        // The column's sections, both, give way to this one condition.
        let mut filters = self.column_filters.clone();
        let at = filters.iter().position(|f| f.column == *column);
        filters.retain(|f| f.column != *column);
        match (at, condition) {
            (Some(at), Some(condition)) => {
                filters.insert(at, ColumnFilter { column: column.clone(), condition })
            }
            (None, Some(condition)) => {
                filters.push(ColumnFilter { column: column.clone(), condition })
            }
            (Some(_), None) | (None, None) => {}
        }
        let builder = self.builder_without_text(column);
        self.refilter(filters, builder, self.filter_context, cx)
    }

    /// Sets the filter a filter builder makes, kept beside the column
    /// conditions; `None` clears it.
    pub fn set_built_filter(&mut self, filter: Option<Filter>, cx: &mut Context<Self>) -> bool {
        self.set_filter_tree(filter.map(FilterTree::Filter), cx)
    }

    /// Sets the filter builder's tree, kept beside the column
    /// conditions; `None` clears it. Its relative dates are measured
    /// again whenever the host sets a new day. A rule the tree cannot
    /// make is refused as a column condition would be.
    pub fn set_filter_tree(&mut self, tree: Option<FilterTree>, cx: &mut Context<Self>) -> bool {
        self.try_filter_tree(tree, cx).is_ok()
    }

    /// [`GridState::set_filter_tree`], saying why when it refuses.
    pub fn try_filter_tree(
        &mut self,
        tree: Option<FilterTree>,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        self.refilter(self.column_filters.clone(), tree, self.filter_context, cx)
    }

    /// Clears every condition and the built filter.
    pub fn clear_filters(&mut self, cx: &mut Context<Self>) {
        _ = self.refilter(Vec::new(), None, self.filter_context, cx);
    }

    /// The view's time zone, in minutes east of UTC: the filter
    /// context's offset, once the host has set one, otherwise UTC.
    /// Date-times show and are typed in it.
    pub fn time_zone_minutes(&self) -> i32 {
        self.zone()
    }

    pub(crate) fn zone(&self) -> i32 {
        self.filter_context.map_or(0, |context| context.utc_offset_minutes)
    }

    /// Sets the day, zone and week start that relative dates use, and
    /// measures any relative date already set from them. The host
    /// passes them; the grid reads no clock. Until it does, relative
    /// dates are refused.
    pub fn set_filter_context(&mut self, context: FilterContext, cx: &mut Context<Self>) -> bool {
        self.refilter(self.column_filters.clone(), self.builder.clone(), Some(context), cx).is_ok()
    }

    /// What relative dates are measured from, once the host set it.
    pub fn filter_context(&self) -> Option<FilterContext> {
        self.filter_context
    }

    /// The built filter and the column conditions as one filter, or
    /// why a condition cannot be made.
    pub(crate) fn combined(
        &self,
        filters: &[ColumnFilter],
        builder: Option<&FilterTree>,
        context: Option<&FilterContext>,
    ) -> Result<Option<Filter>, String> {
        let specs = self.table().specs();
        let mut parts: Vec<Filter> = match builder {
            Some(tree) => tree.to_filter(specs, context).map_err(|e| e.to_string())?,
            None => None,
        }
        .into_iter()
        .collect();
        // One part per column, in the order columns were first set: a
        // column with two sections is a group of its own.
        let mut columns: Vec<(&ColumnId, Vec<Filter>)> = Vec::new();
        for filter in filters {
            let made = FilterTree::Rule(filter.clone()).to_filter(specs, context);
            let made = made.map_err(|error| format!("{}: {error}", filter.column.as_str()))?;
            match columns.iter_mut().find(|(id, _)| **id == filter.column) {
                Some((_, leaves)) => leaves.extend(made),
                None => columns.push((&filter.column, made.into_iter().collect())),
            }
        }
        for (id, mut leaves) in columns {
            parts.push(match leaves.len() {
                0 => continue,
                1 => leaves.remove(0),
                _ if self.column_any.contains(id) => Filter::Any(leaves),
                _ => Filter::All(leaves),
            });
        }
        // A part naming a function the table does not know goes.
        let functions = self.table().functions();
        if let Some(name) = parts.iter().find_map(|part| functions.first_unknown(part)) {
            return Err(SourceError::UnknownFunction(name.to_owned()).to_string());
        }
        let out = self.hidden_rows.filters();
        let alone = filters.is_empty() && out.is_empty();
        parts.extend(out);
        Ok(match parts.len() {
            0 => None,
            1 if alone => parts.pop(),
            _ => Some(Filter::All(parts)),
        })
    }

    pub(crate) fn refilter(
        &mut self,
        filters: Vec<ColumnFilter>,
        builder: Option<FilterTree>,
        context: Option<FilterContext>,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let before = self.filter_step();
        let refuse = |why: String, cx: &mut Context<Self>| {
            cx.emit(GridEvent::Refused(why.clone()));
            Err(why)
        };
        let filter = match self.combined(&filters, builder.as_ref(), context.as_ref()) {
            Ok(filter) => filter,
            Err(why) => return refuse(why, cx),
        };
        let mut query = self.query.clone();
        query.filter = filter;
        if let Err(error) = self.try_query(&query) {
            return refuse(error.to_string(), cx);
        }
        self.column_filters = filters;
        // A join outlives neither of its two sections.
        let any = std::mem::take(&mut self.column_any);
        self.column_any = any.into_iter().filter(|id| self.column_sections(id).both()).collect();
        self.builder = builder;
        // A new zone writes every date-time in view anew, whether or
        // not the rows change.
        let zone = |context: Option<FilterContext>| context.map(|c| c.utc_offset_minutes);
        let rezoned = zone(self.filter_context) != zone(context);
        self.filter_context = context;
        self.note_filter_step(before);
        if !self.query.same_as(&query) {
            self.query = query;
            self.changed(cx);
        } else if rezoned {
            cx.notify();
        }
        Ok(())
    }

    /// The values a shown column's menu lists, with counts over the
    /// rows the built filter, the other columns' conditions and the
    /// search keep: what choosing in this menu would give. The built
    /// filter stays whole, even where it tests this column, since the
    /// menu does not replace it, but for a text test the menu set. A needle narrows text and choice
    /// values.
    pub fn facet(&self, column: usize, needle: &str) -> Option<Facet> {
        let id = &self.spec(column)?.id;
        let others: Vec<ColumnFilter> =
            self.column_filters.iter().filter(|f| f.column != *id).cloned().collect();
        let builder = self.builder_without_text(id);
        let filter = self.combined(&others, builder.as_ref(), self.filter_context.as_ref()).ok()?;
        facet_over(self.table(), &self.query, filter.as_ref(), id, needle).ok()
    }

    pub(crate) fn shown_ids(&self) -> Vec<ColumnId> {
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
        self.find_move(text, if backward { Step::Previous } else { Step::Next }, cx)
    }

    /// Like [`GridState::find_step`] forward, but a match in the
    /// active cell itself counts: where a find begins.
    pub fn find_first(
        &mut self,
        text: &str,
        cx: &mut Context<Self>,
    ) -> Option<(Cell, usize, usize)> {
        self.find_move(text, Step::Here, cx)
    }

    /// How many cells of the shown rows and columns hold `text`, and
    /// whether there were more than one find collects.
    pub fn find_count(&mut self, text: &str) -> (usize, bool) {
        if self.is_paged() {
            // The count comes with the source's answer.
            let counted = self.find_paged(text, FindStep::Here, false);
            return counted.map_or((0, false), |(_, _, total)| (total, false));
        }
        let result = self.result();
        match find(self.table(), &result.rows, &self.shown_ids(), text) {
            Ok(found) => (found.matches.len(), found.truncated),
            Err(_) => (0, false),
        }
    }

    fn find_move(
        &mut self,
        text: &str,
        step: Step,
        cx: &mut Context<Self>,
    ) -> Option<(Cell, usize, usize)> {
        if self.is_paged() {
            let step = match step {
                Step::Next => FindStep::Next,
                Step::Previous => FindStep::Previous,
                Step::Here => FindStep::Here,
            };
            let hit = self.find_paged(text, step, true);
            if let Some(why) = self.take_find_refusal() {
                self.refuse(why, cx);
            }
            if hit.is_some() {
                cx.emit(GridEvent::SelectionChanged);
                cx.notify();
            }
            return hit;
        }
        let result = self.result();
        let found = find(self.table(), &result.rows, &self.shown_ids(), text).ok()?;
        let at = (self.selection.active.row, self.selection.active.column);
        let hit = match step {
            Step::Next => found.next(Some(at)),
            Step::Previous => found.previous(Some(at)),
            Step::Here => {
                let here = found.matches.partition_point(|m| (m.row, m.column_at) < at);
                found.matches.get(here).or_else(|| found.matches.first())
            }
        }?
        .clone();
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
