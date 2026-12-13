// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::ops::Range;

use crate::{
    ColumnId, ColumnSpec, Facet, FacetRequest, FindReply, FindRequest, RowId, Value, ViewQuery,
};

/// What a source can do itself. A view asks the source for what it
/// supports and does the rest locally, or turns the feature off.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Capabilities {
    /// Runs [`ViewQuery::filter`].
    pub filter: bool,
    /// Runs [`ViewQuery::search`] with the default options.
    pub search: bool,
    /// Runs [`ViewQuery::search`] with any
    /// [`ViewQuery::search_options`]: whole words, exact case and
    /// regular expressions.
    pub search_options: bool,
    /// Runs [`ViewQuery::sort`].
    pub sort: bool,
    /// Runs [`ViewQuery::group_by`].
    pub group: bool,
    /// Runs [`ViewQuery::aggregates`].
    pub aggregate: bool,
    /// Takes [`Edit`]s.
    pub edit: bool,
    /// Whether row counts are exact.
    pub exact_count: bool,
    /// Answers [`DataSource::facet`]: a column's distinct values over
    /// the whole result, for filter menus.
    pub facet: bool,
    /// Answers [`DataSource::find`]: the next cell holding a text over
    /// the whole result.
    pub find: bool,
    /// Answers [`DataSource::pivot`]: a query's pivot over the whole
    /// result.
    pub pivot: bool,
    /// Prefers rows by key: a block next to rows already loaded is
    /// asked for with [`PageRequest::After`] or [`PageRequest::Before`]
    /// that row, as an index answers at any depth. Jumps, and blocks
    /// with no loaded neighbour, still ask by position.
    pub seek: bool,
    /// Runs [`ViewQuery::tree`]: a page of a tree's rows in tree order,
    /// as its expansion shows them, each with its [`TreePlace`].
    pub tree: bool,
    /// Takes [`Edit::RenameColumn`]: a column's title changed in place.
    pub rename_columns: bool,
    /// Takes [`Edit::AddColumn`], [`Edit::MoveColumn`],
    /// [`Edit::RetypeColumn`] and [`Edit::DeleteColumn`], and answers
    /// [`DataSource::preview_retype`].
    pub edit_columns: bool,
}

/// Which rows of a level a fetch wants.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum PageRequest {
    /// Rows by position in the result.
    Range(Range<usize>),
    /// Up to `limit` rows after a known row, for sources that page
    /// by key.
    After {
        /// The known row.
        row: RowId,
        /// The most rows wanted.
        limit: usize,
    },
    /// Up to `limit` rows before a known row.
    Before {
        /// The known row.
        row: RowId,
        /// The most rows wanted.
        limit: usize,
    },
}

/// A request for one window of rows.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct FetchRequest {
    /// The view the rows come from.
    pub query: ViewQuery,
    /// The group whose children are wanted; empty for the top level.
    pub group_path: Vec<Value>,
    /// Which rows of that level.
    pub page: PageRequest,
}

/// One row of a [`Page`].
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum PageRow {
    /// A group's header.
    Group {
        /// The value the group's rows share.
        key: Value,
        /// How many data rows the group holds.
        count: usize,
        /// The query's aggregates over the group, in order.
        aggregates: Vec<Value>,
    },
    /// A data row.
    Data {
        /// The row's stable ID.
        id: RowId,
        /// The cells of the query's columns, in order.
        values: Vec<Value>,
    },
}

/// How many rows a level holds, as far as the source knows.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Count {
    /// Exactly this many.
    Exact(usize),
    /// This many or more.
    AtLeast(usize),
    /// The source cannot say.
    Unknown,
}

/// One window of rows, and how many the level holds.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Page {
    /// The rows asked for.
    pub rows: Vec<PageRow>,
    /// How many rows the level holds in all.
    pub count: Count,
    /// The query's aggregates over every data row of the level, in
    /// order: for the top level, the view's totals; for a group, the
    /// group's own figures. Empty when the query asks for none.
    pub totals: Vec<Value>,
    /// For a query with a tree, where each row sits in it, one per row
    /// in order; empty otherwise.
    pub tree: Vec<TreePlace>,
}

impl FetchRequest {
    /// A request for rows of a query: `group_path` names the group whose
    /// children are wanted (empty for the top level), `page` which.
    pub fn new(query: ViewQuery, group_path: Vec<Value>, page: PageRequest) -> Self {
        Self { query, group_path, page }
    }
}

impl Page {
    /// A page of rows and the level's count, with no totals and no
    /// places in a tree; add them with [`with_totals`](Self::with_totals)
    /// and [`with_tree`](Self::with_tree).
    ///
    /// ```
    /// use grid_core::{Count, Page, PageRow, RowId, TreePlace, Value};
    /// let rows = vec![PageRow::Data { id: RowId(1), values: vec![Value::Int(7)] }];
    /// let page = Page::new(rows, Count::Exact(1))
    ///     .with_totals(vec![Value::Int(7)])
    ///     .with_tree(vec![TreePlace::new(0, 0, false)]);
    /// assert_eq!(page.totals, [Value::Int(7)]);
    /// ```
    pub fn new(rows: Vec<PageRow>, count: Count) -> Self {
        Self { rows, count, totals: Vec::new(), tree: Vec::new() }
    }

    /// The same page with the query's aggregates over the level.
    pub fn with_totals(self, totals: Vec<Value>) -> Self {
        Self { totals, ..self }
    }

    /// The same page with each row's place in a tree.
    pub fn with_tree(self, tree: Vec<TreePlace>) -> Self {
        Self { tree, ..self }
    }
}

/// Where a row of a tree sits: how deep, and whether rows are under it
/// and show.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
#[non_exhaustive]
pub struct TreePlace {
    /// How many ancestors the row has shown above it.
    pub depth: usize,
    /// How many rows are directly under it.
    pub children: usize,
    /// Whether they follow it.
    pub open: bool,
}

impl TreePlace {
    /// A row `depth` deep with `children` rows directly under it, shown
    /// when `open`.
    pub fn new(depth: usize, children: usize, open: bool) -> Self {
        Self { depth, children, open }
    }
}

/// One edit against a source.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Edit {
    /// Sets one cell.
    SetCell {
        /// The row, by ID.
        row: RowId,
        /// The column.
        column: ColumnId,
        /// The new value, of the column's type or null.
        value: Value,
    },
    /// A new row, before the row named, or at the end when that is
    /// `None` or not in the table.
    InsertRow {
        /// One value per column of the schema, in order.
        values: Vec<Value>,
        /// The row the new one goes before.
        before: Option<RowId>,
    },
    /// Removes a row. Its ID is never handed out again.
    DeleteRow {
        /// The row.
        row: RowId,
    },
    /// Puts a deleted row back under its ID, before the row named or
    /// at the end. Undo uses this, so a row comes back where it was.
    RestoreRow {
        /// The deleted row's ID.
        row: RowId,
        /// Its values, one per column.
        values: Vec<Value>,
        /// The row it goes before.
        before: Option<RowId>,
    },
    /// Moves a row before another, or to the end. The order is the
    /// table's own, which an unsorted view shows.
    MoveRow {
        /// The row moved.
        row: RowId,
        /// The row it goes before; `None` is the end.
        before: Option<RowId>,
    },
    /// Gives a column a new title, its ID unchanged: a schema
    /// operation. The title is trimmed; an empty one, or one longer
    /// than [`crate::limits::MAX_TITLE_CHARS`], is refused.
    RenameColumn {
        /// The column.
        column: ColumnId,
        /// Its new title.
        title: String,
    },
    /// Adds a column before the column named, or at the end: a schema
    /// operation. Rows named in `values` take those values, the rest
    /// are empty; undoing a delete puts the values back this way.
    AddColumn {
        /// The new column's declaration; its ID must be new.
        spec: Box<ColumnSpec>,
        /// The column it goes before; `None` is the end.
        before: Option<ColumnId>,
        /// Values by row ID.
        values: Vec<(RowId, Value)>,
    },
    /// Removes a column and its values: a schema operation.
    DeleteColumn {
        /// The column.
        column: ColumnId,
    },
    /// Moves a column before another, or to the end: a schema
    /// operation on the table's own order.
    MoveColumn {
        /// The column moved.
        column: ColumnId,
        /// The column it goes before; `None` is the end.
        before: Option<ColumnId>,
    },
    /// Gives a column a new declaration, usually a new type, its ID
    /// and place unchanged: a schema operation. Values convert as
    /// [`crate::convert_value`] says, and those that do not become
    /// empty; rows named in `values` take those values instead, which
    /// is how an undo puts back what was there.
    RetypeColumn {
        /// The column.
        column: ColumnId,
        /// Its new declaration; its ID is ignored.
        spec: Box<ColumnSpec>,
        /// Values by row ID, set in place of converting.
        values: Vec<(RowId, Value)>,
    },
}

impl Edit {
    /// A new row at the end.
    pub fn insert(values: Vec<Value>) -> Self {
        Self::InsertRow { values, before: None }
    }

    /// Whether the edit adds, removes or moves a row, rather than
    /// changing a cell or the schema.
    pub fn is_structural(&self) -> bool {
        !matches!(self, Self::SetCell { .. }) && !self.is_schema()
    }

    /// Whether the edit changes the columns rather than the rows.
    pub fn is_schema(&self) -> bool {
        matches!(
            self,
            Self::RenameColumn { .. }
                | Self::AddColumn { .. }
                | Self::DeleteColumn { .. }
                | Self::MoveColumn { .. }
                | Self::RetypeColumn { .. }
        )
    }

    /// Retypes a column to `ty`, as [`crate::retyped_spec`] declares it.
    pub fn retype(spec: &ColumnSpec, ty: crate::ColumnType) -> Self {
        Self::RetypeColumn {
            column: spec.id.clone(),
            spec: Box::new(crate::retyped_spec(spec, ty)),
            values: Vec::new(),
        }
    }
}

/// What changed in a source, by its own edits or by someone else's.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum Change {
    /// A cell changed.
    Cell {
        /// The row.
        row: RowId,
        /// The column.
        column: ColumnId,
        /// The value before.
        old: Value,
        /// The value now.
        new: Value,
    },
    /// A row was added, or put back.
    Inserted {
        /// The row.
        row: RowId,
    },
    /// A row was removed. `before` is the row that followed it, so
    /// putting it back can put it where it was.
    Deleted {
        /// The row.
        row: RowId,
        /// Its values when it was removed.
        values: Vec<Value>,
        /// The row that followed it; `None` is the end.
        before: Option<RowId>,
    },
    /// A row moved: `from` is the row it was before, `to` the row it
    /// is before now; `None` is the end.
    Moved {
        /// The row.
        row: RowId,
        /// The row it was before.
        from: Option<RowId>,
        /// The row it is before now.
        to: Option<RowId>,
    },
    /// A column was given a new title.
    Renamed {
        /// The column.
        column: ColumnId,
        /// The title before.
        old: String,
        /// The title now.
        new: String,
    },
    /// A column was added, or put back.
    ColumnAdded {
        /// The column.
        column: ColumnId,
    },
    /// A column was removed, with what it held, so putting it back
    /// puts back its values where it was.
    ColumnDeleted {
        /// Its declaration.
        spec: Box<ColumnSpec>,
        /// The column that followed it; `None` is the end.
        before: Option<ColumnId>,
        /// Its non-empty values by row ID.
        values: Vec<(RowId, Value)>,
    },
    /// A column moved: `from` is the column it was before, `to` the
    /// one it is before now; `None` is the end.
    ColumnMoved {
        /// The column.
        column: ColumnId,
        /// The column it was before.
        from: Option<ColumnId>,
        /// The column it is before now.
        to: Option<ColumnId>,
    },
    /// A column was given a new declaration, usually a new type.
    Retyped {
        /// The column.
        column: ColumnId,
        /// Its declaration before.
        old: Box<ColumnSpec>,
        /// Its non-empty values before, by row ID.
        values: Vec<(RowId, Value)>,
    },
    /// Too much changed to list; fetch again.
    Reset,
}

impl Change {
    /// The edit that takes this change back, if there is one.
    pub fn inverse(&self) -> Option<Edit> {
        Some(match self {
            Self::Cell { row, column, old, .. } => {
                Edit::SetCell { row: *row, column: column.clone(), value: old.clone() }
            }
            Self::Inserted { row } => Edit::DeleteRow { row: *row },
            Self::Deleted { row, values, before } => {
                Edit::RestoreRow { row: *row, values: values.clone(), before: *before }
            }
            Self::Moved { row, from, .. } => Edit::MoveRow { row: *row, before: *from },
            Self::Renamed { column, old, .. } => {
                Edit::RenameColumn { column: column.clone(), title: old.clone() }
            }
            Self::ColumnAdded { column } => Edit::DeleteColumn { column: column.clone() },
            Self::ColumnDeleted { spec, before, values } => Edit::AddColumn {
                spec: spec.clone(),
                before: before.clone(),
                values: values.clone(),
            },
            Self::ColumnMoved { column, from, .. } => {
                Edit::MoveColumn { column: column.clone(), before: from.clone() }
            }
            Self::Retyped { column, old, values } => Edit::RetypeColumn {
                column: column.clone(),
                spec: old.clone(),
                values: values.clone(),
            },
            Self::Reset => return None,
        })
    }

    /// The edits that take a batch of changes back, newest first.
    pub fn undo_all(changes: &[Change]) -> Vec<Edit> {
        changes.iter().rev().filter_map(Self::inverse).collect()
    }
}

/// Why a source refused a request. A refused batch of edits changed
/// nothing.
///
/// More reasons may come in later versions, so a match outside this
/// crate ends with a wildcard:
///
/// ```
/// use grid_core::SourceError;
///
/// fn retry(error: &SourceError) -> bool {
///     match error {
///         SourceError::Failed(_) | SourceError::Conflict => true,
///         _ => false,
///     }
/// }
/// assert!(retry(&SourceError::Conflict));
/// ```
///
/// A match without one does not compile:
///
/// ```compile_fail,E0004
/// use grid_core::SourceError;
///
/// fn name(error: &SourceError) -> &'static str {
///     match error {
///         SourceError::UnknownRow(_) => "row",
///         SourceError::UnknownColumn => "column",
///         SourceError::WrongType(_) => "type",
///         SourceError::Limit(_) => "limit",
///         SourceError::Conflict => "conflict",
///         SourceError::Unsupported(_) => "unsupported",
///         SourceError::Failed(_) => "failed",
///         SourceError::Refused(_) => "refused",
///     }
/// }
/// ```
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub enum SourceError {
    /// No row has this ID.
    UnknownRow(RowId),
    /// No column has the ID asked for.
    UnknownColumn,
    /// A value is not of the column's type.
    WrongType(ColumnId),
    /// A limit in [`crate::limits`] or [`crate::Limits`] was reached;
    /// says which.
    Limit(&'static str),
    /// The edit lost to another change.
    Conflict,
    /// The source cannot do this; says what.
    Unsupported(&'static str),
    /// The source failed for a reason of its own.
    Failed(String),
    /// Refused by the grid in this view, whatever the source can do;
    /// says why.
    Refused(&'static str),
    /// A query names a function no registry holds; says which.
    UnknownFunction(String),
    /// A query uses a registered function as it cannot be used: over
    /// a column type it does not take, with parameters not of its
    /// types, or it failed when called. Says which and why.
    FunctionMisuse(String, &'static str),
}

impl fmt::Display for SourceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownRow(row) => write!(f, "unknown row {}", row.0),
            Self::UnknownColumn => f.write_str("unknown column"),
            Self::WrongType(column) => write!(f, "wrong type for column {}", column.as_str()),
            Self::Limit(which) => write!(f, "limit exceeded: {which}"),
            Self::Conflict => f.write_str("the edit conflicts with another change"),
            Self::Unsupported(what) => write!(f, "the source does not support {what}"),
            Self::Failed(why) => write!(f, "the source failed: {why}"),
            Self::Refused(why) => f.write_str(why),
            Self::UnknownFunction(name) => write!(f, "no function is registered as {name:?}"),
            Self::FunctionMisuse(name, why) => write!(f, "the function {name:?} {why}"),
        }
    }
}

impl std::error::Error for SourceError {}

/// Where a grid's rows come from. An in-memory table, a query against
/// the engine and a remote service all look like this.
pub trait DataSource {
    /// The columns, in order.
    fn schema(&self) -> &[ColumnSpec];
    /// What the source does itself.
    fn capabilities(&self) -> Capabilities;
    /// One window of rows of the query's result.
    fn fetch(&mut self, request: &FetchRequest) -> Result<Page, SourceError>;
    /// Applies edits in order, all or nothing, and reports what
    /// changed.
    fn apply(&mut self, edits: &[Edit]) -> Result<Vec<Change>, SourceError>;
    /// Changes made since the last call, including other parties'.
    fn changes(&mut self) -> Vec<Change>;
    /// A column's distinct values with their counts over the whole
    /// result. A source that does not count them says so, and a view
    /// counts the rows it has loaded, or shows no checklist.
    fn facet(&mut self, _request: &FacetRequest) -> Result<Facet, SourceError> {
        Err(SourceError::Unsupported("facets"))
    }
    /// The next cell holding a text, over the whole result. A source
    /// that does not look says so, and a view looks in the rows it has
    /// loaded.
    fn find(&mut self, _request: &FindRequest) -> Result<FindReply, SourceError> {
        Err(SourceError::Unsupported("find"))
    }
    /// A query's pivot over the whole result, laid out, its rows in
    /// the spec's `row_order` as `grid_query::pivot` orders them. A
    /// source that does not pivot says so, and a view shows no pivot.
    fn pivot(&mut self, _query: &ViewQuery) -> Result<crate::PivotResult, SourceError> {
        Err(SourceError::Unsupported("pivot"))
    }
    /// What retyping a column to `spec` would do to its values, counted
    /// over the whole column by the source, before it runs. A source
    /// that does not count says so.
    fn preview_retype(
        &mut self,
        _column: &ColumnId,
        _spec: &ColumnSpec,
    ) -> Result<crate::RetypePreview, SourceError> {
        Err(SourceError::Unsupported("retype previews"))
    }
}
