// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use grid_core::{
    Comparator, Direction, Filter, OpenGroups, RowId, SourceError, Table, Value, ViewQuery,
};

use crate::keys::{Key, compared_keys, keys};
use crate::{Bitmap, Stage, aggregate, matching, search_with};

/// One row of a flattened result.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum ViewRow {
    /// A group's header.
    Group {
        /// Nesting level; the top level is 0.
        depth: usize,
        /// The group keys from the top level down to this group.
        path: Vec<Value>,
        /// How many data rows the group holds, open or not.
        count: usize,
        /// The query's aggregates over the group, in order.
        aggregates: Vec<Value>,
        /// Whether the group's rows follow.
        open: bool,
    },
    /// A data row.
    Data {
        /// Nesting level: the number of groups it is in.
        depth: usize,
        /// Its position in the table's own order.
        row: u32,
        /// Its stable ID.
        id: RowId,
    },
}

impl ViewRow {
    /// Nesting level of the row.
    pub fn depth(&self) -> usize {
        match self {
            Self::Group { depth, .. } | Self::Data { depth, .. } => *depth,
        }
    }
}

/// A query's result: the rows to show, in order.
#[derive(Clone, Debug, PartialEq, Default)]
#[non_exhaustive]
pub struct ViewResult {
    /// Group headers and data rows, in the order shown.
    pub rows: Vec<ViewRow>,
    /// How many data rows passed the filter and the search.
    pub matched: usize,
    /// The aggregates over every matched row.
    pub totals: Vec<Value>,
    /// In a tree, one entry per row: the node it is when it has rows
    /// under it. Empty when the query is not a tree.
    pub tree: Vec<Option<crate::TreeNode>>,
}

impl ViewResult {
    /// Rows in view order, how many data rows the query kept, and the
    /// totals; no tree.
    pub fn new(rows: Vec<ViewRow>, matched: usize, totals: Vec<Value>) -> Self {
        Self { rows, matched, totals, tree: Vec::new() }
    }
}

struct Plan<'a> {
    table: &'a Table,
    /// The query's expansion, indexed once for every group.
    open: OpenGroups<'a>,
    /// Matched rows in final order.
    rows: &'a [u32],
    /// One key vector per grouping level, in the same order.
    group_keys: &'a [Vec<Key>],
    group_columns: Vec<usize>,
    aggregates: Vec<(usize, grid_core::AggregateFn)>,
}

impl Plan<'_> {
    fn totals(&self, rows: &[u32]) -> Vec<Value> {
        self.aggregates
            .iter()
            .map(|(column, function)| aggregate(self.table, *column, *function, rows))
            .collect()
    }

    fn emit(
        &self,
        level: usize,
        from: usize,
        to: usize,
        path: &mut Vec<Value>,
        out: &mut Vec<ViewRow>,
    ) {
        if level == self.group_columns.len() {
            for row in &self.rows[from..to] {
                let id = self.table.row_id(*row as usize).unwrap_or(RowId(0));
                out.push(ViewRow::Data { depth: level, row: *row, id });
            }
            return;
        }
        let level_keys = &self.group_keys[level];
        let mut start = from;
        while start < to {
            let mut end = start + 1;
            while end < to && level_keys[end] == level_keys[start] {
                end += 1;
            }
            path.push(self.table.get(self.rows[start] as usize, self.group_columns[level]));
            let open = self.open.is_open(path);
            out.push(ViewRow::Group {
                depth: level,
                path: path.clone(),
                count: end - start,
                aggregates: self.totals(&self.rows[start..end]),
                open,
            });
            if open {
                self.emit(level + 1, start, end, path, out);
            }
            path.pop();
            start = end;
        }
    }
}

/// The rows a filter and a search keep. The search looks in the
/// query's columns, or in every column when it names none.
pub(crate) fn kept(
    table: &Table,
    filter: Option<&Filter>,
    query: &ViewQuery,
) -> Result<Bitmap, SourceError> {
    let column = |id| table.column_index(id).ok_or(SourceError::UnknownColumn);
    let mut keep = match filter {
        Some(filter) => matching(table, filter)?,
        None => Bitmap::new(table.len(), true),
    };
    if !query.search.trim().is_empty() {
        let mut searched = Vec::new();
        for id in &query.columns {
            searched.push(column(id)?);
        }
        if searched.is_empty() {
            searched = (0..table.specs().len()).collect();
        }
        keep.and(&search_with(table, &query.search, &query.search_options, &searched));
    }
    Ok(keep)
}

/// Runs a query against a table.
pub fn execute(table: &Table, query: &ViewQuery) -> Result<ViewResult, SourceError> {
    // With no flag to stop it, the run always finishes.
    run(table, query, None).map(Option::unwrap_or_default)
}

/// Runs a query against a table as [`execute`] does, giving up between
/// its stages once `cancel` is set: then `Ok(None)`. A run that
/// finishes gives exactly what [`execute`] gives, refusals included;
/// one stopped gives `Ok(None)` even for a query `execute` refuses
/// past that stage, so [`check`](crate::check) a query first.
pub fn execute_until(
    table: &Table,
    query: &ViewQuery,
    cancel: &crate::Cancel,
) -> Result<Option<ViewResult>, SourceError> {
    run(table, query, Some(cancel))
}

/// Where the sort stage starts in a query's progress: filtering takes
/// the part before it.
const SORT_FROM: f32 = 0.3;
/// Where arranging starts in a query's progress: sorting takes the part
/// before it.
const ARRANGE_FROM: f32 = 0.8;

fn run(
    table: &Table,
    query: &ViewQuery,
    cancel: Option<&crate::Cancel>,
) -> Result<Option<ViewResult>, SourceError> {
    let stopped = || cancel.is_some_and(crate::Cancel::is_cancelled);
    if query.pivot.is_some() {
        // A pivot's rows and columns are not a flat view's.
        return Err(SourceError::Unsupported("a pivot here; use grid_query::pivot"));
    }
    crate::aggregate::refuse_unknown_in(
        table,
        query.aggregates.iter().map(|spec| (&spec.column, &spec.function)),
    )?;
    let report = |stage, done| {
        if let Some(cancel) = cancel {
            cancel.report(stage, done);
        }
    };
    report(Stage::Filtering, 0.0);
    let keep = kept(table, query.filter.as_ref(), query)?;
    if stopped() {
        return Ok(None);
    }
    report(Stage::Sorting, SORT_FROM);
    let kept_rows = keep.ones();
    let tree = match &query.tree {
        Some(_) if !query.group_by.is_empty() => {
            return Err(SourceError::Unsupported("grouping the rows of a tree"));
        }
        Some(spec) => Some(crate::tree::parent_column(table, &spec.parent)?),
        None => None,
    };
    // A tree shows the ancestors of the rows kept, for where they are.
    let rows = match tree {
        Some(parent) => crate::tree::with_ancestors(table, parent, &kept_rows),
        None => kept_rows.clone(),
    };
    let Some((sorted, group_keys)) = order(table, query, &rows, cancel)? else {
        return Ok(None);
    };
    if stopped() {
        return Ok(None);
    }
    report(Stage::Arranging, ARRANGE_FROM);
    let Some(parent) = tree else {
        return flatten(table, query, &sorted, &group_keys).map(Some);
    };
    let aggregates = aggregate_columns(table, query)?;
    let open = OpenGroups::new(&query.expanded);
    let laid = crate::tree::lay_out(table, parent, &sorted, &open);
    let plan = Plan {
        table,
        open,
        rows: &kept_rows,
        group_keys: &[],
        group_columns: Vec::new(),
        aggregates,
    };
    let totals = plan.totals(plan.rows);
    Ok(Some(ViewResult { matched: plan.rows.len(), totals, rows: laid.rows, tree: laid.nodes }))
}

/// The columns and functions of the query's aggregates.
fn aggregate_columns(
    table: &Table,
    query: &ViewQuery,
) -> Result<Vec<(usize, grid_core::AggregateFn)>, SourceError> {
    let mut aggregates = Vec::new();
    for spec in &query.aggregates {
        let column = table.column_index(&spec.column).ok_or(SourceError::UnknownColumn)?;
        aggregates.push((column, spec.function));
    }
    Ok(aggregates)
}

/// Rows in sort order: the rows given, ordered by the query's group
/// columns then its sort keys, ties by row ID; with one key vector per
/// grouping level, in that order. `Ok(None)` once `cancel` is set.
pub(crate) type Ordered = (Vec<u32>, Vec<Vec<Key>>);

/// The sort stage: see [`Ordered`].
pub(crate) fn order(
    table: &Table,
    query: &ViewQuery,
    rows: &[u32],
    cancel: Option<&crate::Cancel>,
) -> Result<Option<Ordered>, SourceError> {
    let stopped = || cancel.is_some_and(crate::Cancel::is_cancelled);
    let column = |id| table.column_index(id).ok_or(SourceError::UnknownColumn);
    let mut group_columns = Vec::new();
    for id in &query.group_by {
        group_columns.push(column(id)?);
    }
    // Each key is made, then sorted by: two steps a key.
    let steps = 2 * (group_columns.len() + query.sort.len()).max(1);
    let step = |done: usize| {
        if let Some(cancel) = cancel {
            let share = done as f32 / steps as f32;
            cancel.report(Stage::Sorting, SORT_FROM + (ARRANGE_FROM - SORT_FROM) * share);
        }
    };
    let mut all_keys: Vec<Vec<Key>> = Vec::new();
    for index in &group_columns {
        if stopped() {
            return Ok(None);
        }
        all_keys.push(keys(table, *index, rows, Direction::Ascending));
        step(all_keys.len());
    }
    for sort in &query.sort {
        let index = column(&sort.column)?;
        if table.specs().get(index).is_some_and(|spec| !spec.sortable) {
            return Err(SourceError::Unsupported("sorting by a column that cannot be sorted"));
        }
        let index = sorted_by(table, index)?;
        if !table.derivation_known(index) {
            return Err(SourceError::Unsupported(
                "sorting by a column whose derivation the table does not know",
            ));
        }
        if stopped() {
            return Ok(None);
        }
        all_keys.push(match comparator_of(table, index)? {
            Some(comparator) => compared_keys(table, index, rows, sort.direction, comparator),
            None => keys(table, index, rows, sort.direction),
        });
        step(all_keys.len());
    }
    let ids = table.row_ids();
    // Ties break by row ID. Sorting is stable and runs from the
    // least significant key to the most, so the starting order is the
    // final tie-break: row IDs, which table order already follows
    // unless a deleted row was put back.
    let mut order: Vec<u32> = (0..rows.len() as u32).collect();
    if !all_keys.is_empty() {
        let id_of = |at: u32| ids[rows[at as usize] as usize];
        if !rows.windows(2).all(|pair| ids[pair[0] as usize] < ids[pair[1] as usize]) {
            order.sort_by_key(|at| id_of(*at));
        }
        for (sorted, keys) in all_keys.iter().rev().enumerate() {
            if stopped() {
                return Ok(None);
            }
            crate::radix::sort_by(&mut order, keys);
            step(all_keys.len() + sorted + 1);
        }
    }
    let sorted: Vec<u32> = order.iter().map(|at| rows[*at as usize]).collect();
    let group_keys: Vec<Vec<Key>> = all_keys
        .iter()
        .take(group_columns.len())
        .map(|keys| order.iter().map(|at| keys[*at as usize]).collect())
        .collect();
    Ok(Some((sorted, group_keys)))
}

/// The group, aggregate and flatten stage over rows in sort order and
/// their group keys ([`order`]): group rows with their figures, the
/// rows of open groups, and the totals.
pub(crate) fn flatten(
    table: &Table,
    query: &ViewQuery,
    sorted: &[u32],
    group_keys: &[Vec<Key>],
) -> Result<ViewResult, SourceError> {
    let mut group_columns = Vec::new();
    for id in &query.group_by {
        group_columns.push(table.column_index(id).ok_or(SourceError::UnknownColumn)?);
    }
    let aggregates = aggregate_columns(table, query)?;
    let open = OpenGroups::new(&query.expanded);
    let plan = Plan { table, open, rows: sorted, group_keys, group_columns, aggregates };
    let mut out =
        Vec::with_capacity(if plan.group_columns.is_empty() { plan.rows.len() } else { 64 });
    plan.emit(0, 0, plan.rows.len(), &mut Vec::new(), &mut out);
    let (matched, totals) = (plan.rows.len(), plan.totals(plan.rows));
    Ok(ViewResult { matched, totals, rows: out, tree: Vec::new() })
}

/// The column a sort on the column at `index` reads: the column its
/// spec sorts by, followed one step, or itself.
fn sorted_by(table: &Table, index: usize) -> Result<usize, SourceError> {
    match table.specs().get(index).and_then(|spec| spec.sort_by.as_ref()) {
        Some(other) => table.column_index(other).ok_or(SourceError::UnknownColumn),
        None => Ok(index),
    }
}

/// The registered comparator the column at `index` sorts by, if it
/// names one, or `SourceError::Unsupported` when the table does not
/// know the name.
fn comparator_of(table: &Table, index: usize) -> Result<Option<Comparator>, SourceError> {
    match table.specs().get(index).and_then(|spec| spec.comparator.as_deref()) {
        Some(name) => {
            table.comparators().get(name).map(Some).ok_or(SourceError::Unsupported(
                "sorting with a comparator the table does not know",
            ))
        }
        None => Ok(None),
    }
}
