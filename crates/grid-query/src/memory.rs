// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::rc::Rc;
use std::sync::Arc;

use grid_core::{
    Capabilities, Change, ColumnSpec, Count, DataSource, Edit, Expansion, Facet, FacetRequest,
    FetchRequest, FindReply, FindRequest, Page, PageRequest, PageRow, RowId, SourceError, Table,
    TreePlace, Value, ViewQuery,
};

use crate::{StageRuns, ViewResult, ViewRow, execute, facet_for, find_step};
use grid_core::limits::MAX_BATCH_EDITS;

/// A data source over an in-memory table. It does everything itself.
///
/// ```
/// use grid_core::*;
/// use grid_query::MemorySource;
///
/// let mut table = Table::new(vec![ColumnSpec::new("n", "N", ColumnType::Int)]);
/// let row = table.push(&[Value::Int(1)])?;
/// let mut source = MemorySource::new(table);
///
/// // Edits go in all or nothing: the second is refused, so the first
/// // is not made either.
/// let set = Edit::SetCell { row, column: ColumnId::new("n"), value: Value::Int(2) };
/// let wrong = Edit::SetCell { row, column: ColumnId::new("n"), value: Value::text("two") };
/// assert!(source.apply(&[set.clone(), wrong]).is_err());
/// assert_eq!(source.table().get(0, 0), Value::Int(1));
/// source.apply(&[set])?;
/// assert_eq!(source.table().get(0, 0), Value::Int(2));
/// # Ok::<(), SourceError>(())
/// ```
pub struct MemorySource {
    /// Shared with queries worked out elsewhere; an edit while one
    /// runs goes to a copy, so the query sees the table as it was.
    table: Arc<Table>,
    cache: Option<(u64, ViewQuery, Rc<ViewResult>)>,
    pending: Vec<Change>,
    /// Past how many changes not yet taken they give way to a reset.
    reset_after: Option<usize>,
    stages: crate::stages::Stages,
}

impl MemorySource {
    /// A source over a table.
    pub fn new(table: Table) -> Self {
        Self {
            table: Arc::new(table),
            cache: None,
            pending: Vec::new(),
            reset_after: None,
            stages: crate::stages::Stages::default(),
        }
    }

    /// The table, as edits have left it.
    pub fn table(&self) -> &Table {
        &self.table
    }

    /// How many times each stage of the pipeline has run for
    /// [`view`](Self::view). The rows a filter and search keep are
    /// cached until the filter, the search or a cell they read
    /// changes, or rows are added, deleted or moved; their order until
    /// that, the grouping or the sort, or a cell it reads changes; so a
    /// new sort does not run the filter again, a new expansion runs
    /// only the last stage, and an edit to a column no stage reads runs
    /// neither of the first two. Trees run every stage every time.
    pub fn stage_runs(&self) -> StageRuns {
        self.stages.runs()
    }

    /// Past how many changes not yet taken by
    /// [`changes`](DataSource::changes) the source lists none and says
    /// [`Change::Reset`] in their place, so a consumer fetches again
    /// rather than going through more than it is worth; `None`, as a
    /// new source has it, lists every change. Changes already waiting
    /// past the new limit give way at once. What
    /// [`apply`](DataSource::apply) returns, which undo is built from,
    /// always lists every change.
    pub fn set_reset_after(&mut self, limit: Option<usize>) {
        self.reset_after = limit;
        self.hold_pending();
    }

    /// Past the limit, the waiting changes become one reset; a reset
    /// waiting stands for every change after it.
    fn hold_pending(&mut self) {
        let over = self.reset_after.is_some_and(|limit| self.pending.len() > limit);
        if over || self.pending.contains(&Change::Reset) {
            self.pending = vec![Change::Reset];
        }
    }

    /// Drops every cached result and stage, as a
    /// [`Change::Reset`] asks: the next [`view`](Self::view) runs
    /// every stage.
    pub fn clear_caches(&mut self) {
        self.cache = None;
        self.stages.clear();
    }

    /// The whole result for a query, as shown: closed groups hide
    /// their rows. Cached until the table or the query changes.
    pub fn view(&mut self, query: &ViewQuery) -> Result<Rc<ViewResult>, SourceError> {
        if let Some((version, cached, result)) = &self.cache
            && *version == self.table.version()
            && cached.same_as(query)
        {
            return Ok(result.clone());
        }
        let result = if query.tree.is_some() || query.pivot.is_some() {
            execute(&self.table, query)?
        } else {
            self.stages.run(&self.table, query)?
        };
        let result = Rc::new(result);
        self.cache = Some((self.table.version(), query.clone(), result.clone()));
        Ok(result)
    }

    /// The table as it is now, shared, for a query to run over
    /// elsewhere. Edits made here after it is taken go to a copy, so
    /// it stays as it was.
    pub fn snapshot(&self) -> Arc<Table> {
        self.table.clone()
    }

    /// The result [`view`](Self::view) would give at once from its
    /// cache, if it holds one for this query and the table as it is.
    pub fn cached(&self, query: &ViewQuery) -> Option<Rc<ViewResult>> {
        let (version, cached, result) = self.cache.as_ref()?;
        (*version == self.table.version() && cached.same_as(query)).then(|| result.clone())
    }

    /// Keeps a result worked out elsewhere over the table at
    /// `version` (a [`snapshot`](Self::snapshot)'s
    /// [`Table::version`]), so [`view`](Self::view) gives it for that
    /// query. When the table has changed since, the result is stale:
    /// it is not kept and `false` comes back.
    pub fn keep(&mut self, version: u64, query: &ViewQuery, result: Rc<ViewResult>) -> bool {
        if version != self.table.version() {
            return false;
        }
        self.cache = Some((version, query.clone(), result));
        true
    }

    /// Applies edits in order. Runs of row edits go to the table as
    /// one batch. On an error, the changes made before it.
    fn run(&mut self, edits: &[Edit]) -> Result<Vec<Change>, (SourceError, Vec<Change>)> {
        let mut changes = Vec::with_capacity(edits.len());
        let mut at = 0;
        while at < edits.len() {
            let edit = &edits[at];
            let done = match edit {
                Edit::SetCell { row, column, value } => {
                    at += 1;
                    self.set_cell(*row, column, value)
                }
                Edit::RenameColumn { column, title } => {
                    at += 1;
                    Arc::make_mut(&mut self.table).rename_column(column, title).map(|old| {
                        let new = title.trim().to_owned();
                        vec![Change::Renamed { column: column.clone(), old, new }]
                    })
                }
                edit if edit.is_schema() => {
                    at += 1;
                    crate::schema_edit::run(Arc::make_mut(&mut self.table), edit)
                }
                Edit::InsertRow { values, before: None } => {
                    at += 1;
                    Arc::make_mut(&mut self.table)
                        .push(values)
                        .map(|row| vec![Change::Inserted { row }])
                }
                _ => {
                    let end = edits[at..]
                        .iter()
                        .position(|edit| {
                            !edit.is_structural()
                                || matches!(edit, Edit::InsertRow { before: None, .. })
                        })
                        .map_or(edits.len(), |run| at + run);
                    let run = &edits[at..end];
                    at = end;
                    Arc::make_mut(&mut self.table).restructure(run)
                }
            };
            match done {
                Ok(done) => {
                    self.stages.note(&self.table, &done);
                    changes.extend(done);
                }
                Err(error) => return Err((error, changes)),
            }
        }
        Ok(changes)
    }
}

impl MemorySource {
    /// Sets a cell. A derived cell with a setter sets its inputs, and
    /// the changes are theirs, so undo puts the inputs back.
    fn set_cell(
        &mut self,
        row: grid_core::RowId,
        column: &grid_core::ColumnId,
        value: &grid_core::Value,
    ) -> Result<Vec<Change>, SourceError> {
        let index = self.table.column_index(column).ok_or(SourceError::UnknownColumn)?;
        if self.table.specs()[index].derived.is_some() {
            let sets = self.table.derived_inputs(row, index, value)?;
            let table = Arc::make_mut(&mut self.table);
            let mut changes = Vec::with_capacity(sets.len());
            for (at, old, new) in sets {
                table.set(row, at, &new)?;
                let column = table.specs()[at].id.clone();
                changes.push(Change::Cell { row, column, old, new });
            }
            return Ok(changes);
        }
        let old = Arc::make_mut(&mut self.table).set(row, index, value)?;
        Ok(vec![Change::Cell { row, column: column.clone(), old, new: value.clone() }])
    }

    /// A page of a tree's rows, in tree order as the query's expansion
    /// shows them, each with where it sits.
    fn fetch_tree(&mut self, request: &FetchRequest) -> Result<Page, SourceError> {
        if !request.group_path.is_empty() {
            return Err(SourceError::Unsupported("a group path in a tree"));
        }
        let result = self.view(&request.query)?;
        let len = result.rows.len();
        let at = |id: RowId| {
            (result.rows.iter())
                .position(|row| matches!(row, ViewRow::Data { id: found, .. } if *found == id))
        };
        let range = match &request.page {
            PageRequest::Range(range) => {
                let end = range.end.min(len);
                range.start.min(end)..end
            }
            PageRequest::After { row, limit } => {
                let start = at(*row).ok_or(SourceError::UnknownRow(*row))? + 1;
                start..start.saturating_add(*limit).min(len)
            }
            PageRequest::Before { row, limit } => {
                let end = at(*row).ok_or(SourceError::UnknownRow(*row))?;
                end.saturating_sub(*limit)..end
            }
            _ => return Err(SourceError::Unsupported("this kind of page")),
        };
        let mut wanted = Vec::new();
        for id in &request.query.columns {
            wanted.push(self.table.column_index(id).ok_or(SourceError::UnknownColumn)?);
        }
        let mut rows = Vec::with_capacity(range.len());
        let mut tree = Vec::with_capacity(range.len());
        for at in range {
            let ViewRow::Data { row, id, depth } = &result.rows[at] else { continue };
            let all = self.table.row(*row as usize);
            let values = if wanted.is_empty() {
                all
            } else {
                wanted.iter().map(|column| all[*column].clone()).collect()
            };
            rows.push(PageRow::Data { id: *id, values });
            let node = result.tree.get(at).copied().flatten();
            let children = node.map_or(0, |node| node.children);
            tree.push(TreePlace::new(*depth, children, node.is_some_and(|node| node.open)));
        }
        Ok(Page::new(rows, Count::Exact(len)).with_totals(result.totals.clone()).with_tree(tree))
    }
}

impl DataSource for MemorySource {
    fn schema(&self) -> &[ColumnSpec] {
        self.table.specs()
    }

    fn capabilities(&self) -> Capabilities {
        Capabilities {
            filter: true,
            search: true,
            search_options: true,
            sort: true,
            group: true,
            aggregate: true,
            edit: true,
            exact_count: true,
            facet: true,
            find: true,
            // Positions are as cheap as keys here.
            seek: false,
            pivot: true,
            tree: true,
            rename_columns: true,
            edit_columns: true,
        }
    }

    fn fetch(&mut self, request: &FetchRequest) -> Result<Page, SourceError> {
        if request.query.tree.is_some() {
            return self.fetch_tree(request);
        }
        // A fetch names its group, so it reads the full tree.
        let mut query = request.query.clone();
        query.expanded = Expansion::All;
        let result = self.view(&query)?;
        let depth = request.group_path.len();
        if depth > query.group_by.len() {
            return Err(SourceError::Unsupported("a group path deeper than the grouping"));
        }
        let groups = query.group_by.len();
        let mut current: &[Value] = &[];
        let mut level: Vec<&ViewRow> = Vec::new();
        // The level's figures: the totals at the top, a group's own
        // below it; none for a group that is not there.
        let mut totals = if depth == 0 { result.totals.clone() } else { Vec::new() };
        for row in &result.rows {
            match row {
                ViewRow::Group { depth: at, path, aggregates, .. } => {
                    current = path;
                    if *at == depth && Value::same_path(&path[..depth], &request.group_path) {
                        level.push(row);
                    }
                    if *at + 1 == depth && Value::same_path(path, &request.group_path) {
                        totals = aggregates.clone();
                    }
                }
                ViewRow::Data { .. } => {
                    if depth == groups && Value::same_path(current, &request.group_path) {
                        level.push(row);
                    }
                }
            }
        }
        let at = |id| {
            level
                .iter()
                .position(|row| matches!(row, ViewRow::Data { id: found, .. } if *found == id))
        };
        let range = match &request.page {
            PageRequest::Range(range) => {
                let end = range.end.min(level.len());
                range.start.min(end)..end
            }
            PageRequest::After { row, limit } => {
                let start = at(*row).ok_or(SourceError::UnknownRow(*row))? + 1;
                start..start.saturating_add(*limit).min(level.len())
            }
            PageRequest::Before { row, limit } => {
                let end = at(*row).ok_or(SourceError::UnknownRow(*row))?;
                end.saturating_sub(*limit)..end
            }
            _ => return Err(SourceError::Unsupported("this kind of page")),
        };
        let mut wanted = Vec::new();
        for id in &query.columns {
            wanted.push(self.table.column_index(id).ok_or(SourceError::UnknownColumn)?);
        }
        let rows = level[range]
            .iter()
            .map(|row| match row {
                ViewRow::Group { path, count, aggregates, .. } => PageRow::Group {
                    key: path.last().cloned().unwrap_or(Value::Null),
                    count: *count,
                    aggregates: aggregates.clone(),
                },
                ViewRow::Data { row, id, .. } => {
                    let all = self.table.row(*row as usize);
                    let values = if wanted.is_empty() {
                        all
                    } else {
                        wanted.iter().map(|column| all[*column].clone()).collect()
                    };
                    PageRow::Data { id: *id, values }
                }
            })
            .collect();
        Ok(Page::new(rows, Count::Exact(level.len())).with_totals(totals))
    }

    fn apply(&mut self, edits: &[Edit]) -> Result<Vec<Change>, SourceError> {
        if edits.len() > MAX_BATCH_EDITS {
            return Err(SourceError::Limit("edits in one batch"));
        }
        match self.run(edits) {
            Ok(changes) => {
                if self.pending != [Change::Reset] {
                    self.pending.extend(changes.iter().cloned());
                    self.hold_pending();
                }
                Ok(changes)
            }
            Err((error, done)) => {
                // Taking back what this batch did puts back states the
                // table was just in, so it should not fail; if it does,
                // that is said rather than passed over.
                match self.run(&Change::undo_all(&done)) {
                    Ok(_) => Err(error),
                    Err((undo, _)) => Err(SourceError::Failed(format!(
                        "{error}; taking back the batch failed too: {undo}"
                    ))),
                }
            }
        }
    }

    fn facet(&mut self, request: &FacetRequest) -> Result<Facet, SourceError> {
        facet_for(&self.table, request)
    }

    fn find(&mut self, request: &FindRequest) -> Result<FindReply, SourceError> {
        let result = self.view(&request.query)?;
        find_step(&self.table, &result.rows, request)
    }

    fn pivot(&mut self, query: &ViewQuery) -> Result<grid_core::PivotResult, SourceError> {
        crate::pivot(&self.table, query)
    }

    fn preview_retype(
        &mut self,
        column: &grid_core::ColumnId,
        spec: &ColumnSpec,
    ) -> Result<grid_core::RetypePreview, SourceError> {
        self.table.retype_preview(column, spec)
    }

    fn changes(&mut self) -> Vec<Change> {
        std::mem::take(&mut self.pending)
    }
}
