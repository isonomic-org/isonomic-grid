// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Group rows and aggregates, over a table or a paged source: the
//! text of a group row, opening and closing groups, and the figures
//! of the query's aggregates.

use grid_core::{AggregateFn, ColumnSpec, Expansion, Value};
use grid_formats::display_value;
use grid_query::ViewRow;
use ui::Context;

use crate::state::GridState;

impl GridState {
    pub(crate) fn text_as(
        &mut self,
        row: usize,
        column: usize,
        write: &dyn Fn(&Value, &ColumnSpec) -> String,
    ) -> String {
        if let Some(group) = self.paged.as_ref().and_then(|paged| paged.rows.group(row)) {
            if column != 0 {
                return String::new();
            }
            let (depth, open, count) = (group.depth, group.open, group.count);
            return self.group_text(depth, group.path.last(), open, count, write);
        }
        let schema = self.columns.get(column).copied();
        if let Some(value) = schema.and_then(|schema| self.paged_value(row, schema)) {
            // A row not loaded yet has no text.
            let text = value.zip(self.spec(column)).map(|(value, spec)| write(value, spec));
            return text.unwrap_or_default();
        }
        let result = self.result();
        match result.rows.get(row) {
            Some(ViewRow::Data { row, id, .. }) => {
                let Some(schema) = self.columns.get(column).copied() else { return String::new() };
                let Some(at) = self.position_of(*row, *id) else { return String::new() };
                // A derived cell that could not be derived says so.
                if self.table().derive_failed(at, schema) {
                    return crate::DERIVE_ERROR_TEXT.to_owned();
                }
                let value = self.table().get(at, schema);
                self.spec(column).map(|spec| write(&value, spec)).unwrap_or_default()
            }
            Some(ViewRow::Group { path, count, open, depth, .. }) if column == 0 => {
                let (depth, open, count) = (*depth, *open, *count);
                self.group_text(depth, path.last(), open, count, write)
            }
            _ => String::new(),
        }
    }

    /// A group row's first cell: its key in the format of the column
    /// grouped by, and its row count.
    fn group_text(
        &self,
        depth: usize,
        key: Option<&Value>,
        open: bool,
        count: usize,
        write: &dyn Fn(&Value, &ColumnSpec) -> String,
    ) -> String {
        let grouped = &self.shown_query().group_by;
        let column = grouped.get(depth).and_then(|id| self.table().column_index(id));
        let spec = column.and_then(|index| self.table().specs().get(index));
        let key = match (key, spec) {
            (Some(Value::Null) | None, _) => "(empty)".to_owned(),
            (Some(value), Some(spec)) => write(value, spec),
            (Some(value), None) => format!("{value:?}"),
        };
        let arrow = if open { "▾" } else { "▸" };
        format!("{}{arrow} {key} ({count})", "  ".repeat(depth))
    }

    /// Whether a view row is a group's header.
    pub fn is_group(&mut self, row: usize) -> bool {
        if let Some(paged) = &self.paged {
            return paged.rows.group(row).is_some();
        }
        matches!(self.result().rows.get(row), Some(ViewRow::Group { .. }))
    }

    /// The text of one of the query's aggregates on a group row, in
    /// the format of the column it reads, as its cells show; counts
    /// show as plain numbers. `None` for a row that is not a loaded
    /// group row, or past the aggregates.
    pub fn aggregate_text(&mut self, row: usize, index: usize) -> Option<String> {
        let value = match &self.paged {
            Some(paged) => paged.rows.group(row)?.aggregates.get(index)?.clone(),
            None => match self.result().rows.get(row)? {
                ViewRow::Group { aggregates, .. } => aggregates.get(index)?.clone(),
                _ => return None,
            },
        };
        self.figure(index, &value)
    }

    /// The text of one of the query's aggregates over every row of
    /// the view, formatted as [`aggregate_text`](Self::aggregate_text)
    /// is. Over a paged source, the figures are the source's, and
    /// `None` until it has answered.
    pub fn total_text(&mut self, index: usize) -> Option<String> {
        let value = match &self.paged {
            Some(paged) => paged.rows.totals().get(index)?.clone(),
            None => self.result().totals.get(index)?.clone(),
        };
        self.figure(index, &value)
    }

    /// The figures a group row shows in a column: each of the query's
    /// aggregates over the column, named, in order. `None` for a row
    /// that is not a loaded group row, or a column no aggregate reads.
    /// For each row drawn, whether each column drawn holds a group
    /// row's figures: a group row's first cell runs up to the first,
    /// or across the grid when it has none.
    pub(crate) fn figured(
        &mut self,
        rows: &[(usize, f32, f32, bool)],
        columns: &[(usize, f32, f32, bool)],
        groups: &[bool],
    ) -> Vec<Vec<bool>> {
        let mut figured = Vec::with_capacity(rows.len());
        for ((row, ..), group) in rows.iter().zip(groups) {
            let has = |(column, ..): &(usize, f32, f32, bool)| {
                *group && self.group_figures(*row, *column).is_some()
            };
            figured.push(columns.iter().map(has).collect());
        }
        figured
    }

    pub(crate) fn group_figures(&mut self, row: usize, column: usize) -> Option<String> {
        let schema = *self.columns.get(column)?;
        let id = self.table().specs().get(schema)?.id.clone();
        let reads: Vec<(usize, AggregateFn)> = (self.shown_query().aggregates.iter().enumerate())
            .filter(|(_, aggregate)| aggregate.column == id)
            .map(|(index, aggregate)| (index, aggregate.function))
            .collect();
        if reads.is_empty() || !self.is_group(row) {
            return None;
        }
        let mut figures = Vec::new();
        for (index, function) in reads {
            let Some(name) = figure_name(function) else { continue };
            let text = self.aggregate_text(row, index)?;
            if !text.is_empty() {
                figures.push(format!("{name} {text}"));
            }
        }
        (!figures.is_empty()).then(|| figures.join(" · "))
    }

    fn figure(&self, index: usize, value: &Value) -> Option<String> {
        let aggregate = self.shown_query().aggregates.get(index)?;
        let counted = matches!(
            aggregate.function,
            AggregateFn::Count | AggregateFn::CountValues | AggregateFn::CountDistinct
        );
        if counted || value.is_null() {
            return Some(match value {
                Value::Int(count) => count.to_string(),
                _ => String::new(),
            });
        }
        let column = self.table().column_index(&aggregate.column)?;
        Some(display_value(value, self.table().specs().get(column)?))
    }

    /// Opens or closes the group at a view row, or in a tree the row
    /// with rows under it, by its ID.
    /// Over a paged source the group is found by its path of keys:
    /// opening it fetches its rows, closing it drops them.
    pub fn toggle_group(&mut self, row: usize, cx: &mut Context<Self>) {
        let shown = self.shown_query();
        if shown.group_by != self.query.group_by || shown.tree != self.query.tree {
            // The rows shown are of another grouping than the query's:
            // their groups are not the query's to open or close.
            return;
        }
        let tree = self.tree_path(row);
        let (path, mut open) = match &self.paged {
            _ if tree.is_some() => tree.unwrap_or_default(),
            Some(paged) => {
                let Some(group) = paged.rows.group(row) else { return };
                (group.path, group.open)
            }
            None => {
                let result = self.result();
                let Some(ViewRow::Group { path, open, .. }) = result.rows.get(row) else { return };
                (path.clone(), *open)
            }
        };
        if self.paged.is_none() {
            // As the query has it: the rows shown may be from before an
            // earlier toggle, while a big table's rows are worked out.
            open = grid_core::OpenGroups::new(&self.query.expanded).is_open(&path);
        }
        // Paths are matched as groups are, so a not-a-number key is
        // found again though it is not equal to itself.
        let without = |list: &[Vec<Value>]| {
            list.iter().filter(|p| !Value::same_path(p, &path)).cloned().collect()
        };
        let with = |list: &[Vec<Value>]| list.iter().cloned().chain([path.clone()]).collect();
        self.query.expanded = match (&self.query.expanded, open) {
            (Expansion::All, true) => Expansion::AllExcept(vec![path.clone()]),
            (Expansion::AllExcept(closed), true) => Expansion::AllExcept(with(closed)),
            (Expansion::AllExcept(closed), false) => Expansion::AllExcept(without(closed)),
            (Expansion::None, false) => Expansion::Only(vec![path.clone()]),
            (Expansion::Only(opened), false) => Expansion::Only(with(opened)),
            (Expansion::Only(opened), true) => Expansion::Only(without(opened)),
            (other, _) => other.clone(),
        };
        self.changed(cx);
    }
}

/// The name a group row gives a figure.
/// `None` for a function this version does not know: it shows no figure. A named
/// one shows its name.
fn figure_name(function: AggregateFn) -> Option<&'static str> {
    Some(match function {
        AggregateFn::Count => "Count",
        AggregateFn::CountValues => "Values",
        AggregateFn::CountDistinct => "Distinct",
        AggregateFn::Sum => "Sum",
        AggregateFn::Average => "Average",
        AggregateFn::Min => "Min",
        AggregateFn::Max => "Max",
        AggregateFn::Named(name) => name.as_str(),
        _ => return None,
    })
}
