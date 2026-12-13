// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Per-stage caches for [`crate::MemorySource`]: the rows a filter and
//! search keep, and their order, each kept until something it reads
//! changes; the group, aggregate and flatten stage runs on what they
//! give.

use std::collections::HashMap;
use std::rc::Rc;

use grid_core::{Change, ColumnId, Filter, SortKey, SourceError, Table, ViewQuery};

use crate::ViewResult;
use crate::exec::{Ordered, flatten, kept, order};

/// How many times each stage of the pipeline has run in a
/// [`crate::MemorySource`]. The counts depend only on the queries and
/// edits, never on the machine, so tests can check them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[non_exhaustive]
pub struct StageRuns {
    /// The filter and search stage.
    pub filter: u64,
    /// The sort stage: group keys and sort keys.
    pub sort: u64,
    /// The group, aggregate and flatten stage.
    pub flatten: u64,
}

struct KeptCache {
    version: u64,
    filter: Option<Filter>,
    search: String,
    search_options: grid_core::SearchOptions,
    columns: Vec<ColumnId>,
    rows: Rc<Vec<u32>>,
    generation: u64,
}

struct OrderCache {
    version: u64,
    kept: u64,
    group_by: Vec<ColumnId>,
    sort: Vec<SortKey>,
    ordered: Rc<Ordered>,
}

/// The caches and what has changed since they were made.
#[derive(Default)]
pub(crate) struct Stages {
    runs: StageRuns,
    kept: Option<KeptCache>,
    order: Option<OrderCache>,
    /// The table version after the last change that moved rows: an
    /// insert, delete, move or reset.
    structure: u64,
    /// Per column index, the table version after its last cell change.
    touched: HashMap<usize, u64>,
    generation: u64,
}

impl Stages {
    pub(crate) fn runs(&self) -> StageRuns {
        self.runs
    }

    /// Drops every cache.
    pub(crate) fn clear(&mut self) {
        self.kept = None;
        self.order = None;
    }

    /// Notes changes made to the table, now at `version`.
    pub(crate) fn note(&mut self, table: &Table, changes: &[Change]) {
        let version = table.version();
        for change in changes {
            match change {
                Change::Cell { column, .. } => match table.column_index(column) {
                    Some(index) => {
                        self.touched.insert(index, version);
                        // The derived columns reading it changed too.
                        for (at, spec) in table.specs().iter().enumerate() {
                            if spec.derived.as_ref().is_some_and(|d| d.inputs.contains(column)) {
                                self.touched.insert(at, version);
                            }
                        }
                    }
                    None => self.structure = version,
                },
                Change::Renamed { .. } => {}
                _ => self.structure = version,
            }
        }
    }

    /// Whether nothing a stage made at `made` reads has changed since:
    /// no rows moved, and no cell of `columns` (every column when
    /// `None`) changed.
    fn fresh(&self, made: u64, columns: Option<&[usize]>) -> bool {
        if self.structure > made {
            return false;
        }
        match columns {
            Some(columns) => columns.iter().all(|c| self.touched.get(c).is_none_or(|v| *v <= made)),
            None => self.touched.values().all(|v| *v <= made),
        }
    }

    /// The query's result, re-running only the stages whose inputs
    /// changed. Gives what [`crate::execute`] gives.
    pub(crate) fn run(
        &mut self,
        table: &Table,
        query: &ViewQuery,
    ) -> Result<ViewResult, SourceError> {
        crate::aggregate::refuse_unknown_in(
            table,
            query.aggregates.iter().map(|spec| (&spec.column, &spec.function)),
        )?;
        let index = |ids: &[ColumnId]| -> Option<Vec<usize>> {
            ids.iter().map(|id| table.column_index(id)).collect()
        };
        let searching = !query.search.trim().is_empty();
        let mut read = Vec::new();
        if let Some(filter) = &query.filter {
            filter.columns(&mut read);
        }
        let all = searching && query.columns.is_empty();
        if searching {
            read.extend(query.columns.iter().cloned());
        }
        let kept_fresh = self.kept.as_ref().is_some_and(|cache| {
            let columns = if all { None } else { index(&read) };
            (all || columns.is_some())
                && cache.filter == query.filter
                && cache.search == query.search
                && cache.search_options == query.search_options
                && (!searching || cache.columns == query.columns)
                && self.fresh(cache.version, columns.as_deref())
        });
        if !kept_fresh {
            self.runs.filter += 1;
            let rows = kept(table, query.filter.as_ref(), query)?.ones();
            self.generation += 1;
            self.order = None;
            self.kept = Some(KeptCache {
                version: table.version(),
                filter: query.filter.clone(),
                search: query.search.clone(),
                search_options: query.search_options,
                columns: query.columns.clone(),
                rows: Rc::new(rows),
                generation: self.generation,
            });
        }
        let Some(kept) = &self.kept else { return Ok(ViewResult::default()) };
        let (rows, generation) = (kept.rows.clone(), kept.generation);
        let mut sorted_ids: Vec<ColumnId> = query.group_by.clone();
        for key in &query.sort {
            sorted_ids.push(key.column.clone());
            let by =
                table.column_index(&key.column).and_then(|at| table.specs()[at].sort_by.clone());
            sorted_ids.extend(by);
        }
        let order_fresh = self.order.as_ref().is_some_and(|cache| {
            let columns = index(&sorted_ids);
            columns.is_some()
                && cache.kept == generation
                && cache.group_by == query.group_by
                && cache.sort == query.sort
                && self.fresh(cache.version, columns.as_deref())
        });
        if !order_fresh {
            self.runs.sort += 1;
            let ordered = order(table, query, &rows, None)?.unwrap_or_default();
            self.order = Some(OrderCache {
                version: table.version(),
                kept: generation,
                group_by: query.group_by.clone(),
                sort: query.sort.clone(),
                ordered: Rc::new(ordered),
            });
        }
        let Some(cache) = &self.order else { return Ok(ViewResult::default()) };
        let ordered = cache.ordered.clone();
        self.runs.flatten += 1;
        flatten(table, query, &ordered.0, &ordered.1)
    }
}
