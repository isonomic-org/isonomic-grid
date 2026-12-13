// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};

use crate::{ColumnId, Value};

/// Which way a sort runs. Nulls come last either way.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Direction {
    /// Smallest first.
    Ascending,
    /// Largest first.
    Descending,
}

/// One key of a sort. Later keys break ties of earlier ones; the row
/// ID breaks what ties remain.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SortKey {
    /// The column sorted on.
    pub column: ColumnId,
    /// Which way.
    pub direction: Direction,
}

impl SortKey {
    /// Sorts by the column with this ID, `direction` first.
    pub fn new(column: &str, direction: Direction) -> Self {
        Self { column: ColumnId::new(column), direction }
    }
}

/// How [`Filter::Is`] compares a cell with its value, in the order
/// [`crate::compare`] gives.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Compare {
    /// Equal.
    Eq,
    /// Not equal.
    Ne,
    /// Less than.
    Lt,
    /// Less than or equal.
    Le,
    /// Greater than.
    Gt,
    /// Greater than or equal.
    Ge,
    /// Text contains, ignoring case and accents.
    Contains,
    /// Text starts with, ignoring case and accents.
    StartsWith,
    /// Text ends with, ignoring case and accents.
    EndsWith,
    /// Text equal, ignoring case and accents: "zurich" is "Zürich".
    /// `Eq` is the exact test.
    EqIgnoringCase,
    /// Text contains, case and accents counting.
    ContainsExact,
    /// Text starts with, case and accents counting.
    StartsWithExact,
    /// Text ends with, case and accents counting.
    EndsWithExact,
}

/// A filter expression. A comparison with a null cell is false;
/// `IsNull` is the only test a null passes. Comparisons follow the
/// sort order: not-a-number equals itself and lies above every number.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Filter {
    /// Rows every part keeps. No parts keeps every row.
    All(Vec<Filter>),
    /// Rows some part keeps. No parts keeps none.
    Any(Vec<Filter>),
    /// Rows the inner filter drops.
    Not(Box<Filter>),
    /// Rows whose cell compares with `value` as `compare` says.
    Is {
        /// The column tested.
        column: ColumnId,
        /// How the cell is compared.
        compare: Compare,
        /// What the cell is compared with.
        value: Value,
    },
    /// Rows whose cell equals one of `values`.
    OneOf {
        /// The column tested.
        column: ColumnId,
        /// The values kept.
        values: Vec<Value>,
    },
    /// Rows whose cell is null.
    IsNull {
        /// The column tested.
        column: ColumnId,
    },
    /// Rows with one of these IDs, whatever their cells: how a view
    /// leaves out rows it hides (`Not` of the hidden ones) or keeps
    /// only some (the shown ones, when fewer). IDs not in the table
    /// are passed over.
    Rows {
        /// The rows' IDs.
        ids: std::sync::Arc<[crate::RowId]>,
    },
    /// Rows whose cell passes the filter registered under `name`
    /// ([`crate::Functions`]) with these parameters. A null cell fails
    /// an app's filter. A name the table does not know, a column type
    /// the filter does not test or parameters not of its declared
    /// types are refused before any row is read.
    Named {
        /// The column tested.
        column: ColumnId,
        /// The registered filter's name.
        name: String,
        /// Its parameters, in the order it declares them.
        #[serde(default)]
        params: Vec<Value>,
    },
}

impl Filter {
    /// Whether the expression nests deeper than `limit` levels. A
    /// single test is one level. Looks no deeper than it must.
    pub fn deeper_than(&self, limit: usize) -> bool {
        match self {
            _ if limit == 0 => true,
            Self::All(parts) | Self::Any(parts) => {
                parts.iter().any(|part| part.deeper_than(limit - 1))
            }
            Self::Not(inner) => inner.deeper_than(limit - 1),
            _ => false,
        }
    }
}

/// What an [`Aggregate`] works out over a group's cells. Nulls are
/// skipped except by `Count`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[non_exhaustive]
pub enum AggregateFn {
    /// Rows, nulls included.
    Count,
    /// Non-null cells.
    CountValues,
    /// Distinct non-null values.
    CountDistinct,
    /// The sum of the numbers.
    Sum,
    /// The mean of the numbers.
    Average,
    /// The smallest value, in sort order.
    Min,
    /// The largest value, in sort order.
    Max,
    /// The aggregation registered under this name
    /// ([`crate::Functions`]); a name the table does not know, or one
    /// that does not work over the column's type, is refused.
    Named(crate::FunctionName),
}

/// A figure worked out for every group and for all rows.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Aggregate {
    /// The column it reads.
    pub column: ColumnId,
    /// What it works out.
    pub function: AggregateFn,
}

impl Aggregate {
    /// The figure `function` over the column with this ID.
    pub fn new(column: &str, function: AggregateFn) -> Self {
        Self { column: ColumnId::new(column), function }
    }

    /// The aggregation registered as `name` over the column with this
    /// ID.
    pub fn named(column: &str, name: &str) -> Self {
        Self::new(column, AggregateFn::Named(crate::FunctionName::new(name)))
    }
}

impl Filter {
    /// The filter registered as `name` over the column with this ID,
    /// with these parameters.
    pub fn named(column: &str, name: &str, params: Vec<Value>) -> Self {
        Self::Named { column: ColumnId::new(column), name: name.to_owned(), params }
    }
}

/// Which groups are open. Paths are group keys from the top level.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub enum Expansion {
    /// Every group is open.
    #[default]
    All,
    /// Every group is closed.
    None,
    /// Only these groups are open.
    Only(Vec<Vec<Value>>),
    /// Every group but these is open.
    AllExcept(Vec<Vec<Value>>),
}

impl Expansion {
    /// Whether the group at `path` is open.
    pub fn is_open(&self, path: &[Value]) -> bool {
        match self {
            Self::All => true,
            Self::None => false,
            Self::Only(open) => open.iter().any(|p| Value::same_path(p, path)),
            Self::AllExcept(closed) => !closed.iter().any(|p| Value::same_path(p, path)),
        }
    }
}

impl ViewQuery {
    /// Whether two queries ask the same: equal, or differing only in
    /// that a not-a-number, in a group path or a filter, is not equal
    /// to itself. A query is always the same as a copy of itself.
    pub fn same_as(&self, other: &Self) -> bool {
        // Float formatting is exact, and every not-a-number writes
        // alike, so equal text is the same query.
        self == other || format!("{self:?}") == format!("{other:?}")
    }
}

/// Everything a view asks of its data, as plain serializable data: a
/// saved view, an agent's request and a remote fetch are all this.
///
/// Build it as a literal ending in `..Default::default()`; every field
/// left out keeps everything: all columns, every row, the source's
/// order, no groups.
///
/// ```
/// use grid_core::{
///     Aggregate, AggregateFn, ColumnId, Compare, Direction, Filter, SortKey, Value, ViewQuery,
/// };
///
/// let query = ViewQuery {
///     filter: Some(Filter::Is {
///         column: ColumnId::new("score"),
///         compare: Compare::Ge,
///         value: Value::Int(5),
///     }),
///     search: "ada".into(),
///     sort: vec![SortKey::new("score", Direction::Descending)],
///     group_by: vec![ColumnId::new("team")],
///     aggregates: vec![Aggregate::new("score", AggregateFn::Sum)],
///     ..Default::default()
/// };
/// assert!(query.columns.is_empty());
/// ```
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct ViewQuery {
    /// The columns to return, in order. Empty means all.
    pub columns: Vec<ColumnId>,
    /// Which rows to keep. `None` keeps every row.
    pub filter: Option<Filter>,
    /// Text every returned row must contain in some text column: each
    /// word, in any order, unless [`ViewQuery::search_options`] say
    /// otherwise.
    pub search: String,
    /// How [`ViewQuery::search`] is read. Left out of the saved form
    /// while they are the default.
    #[serde(skip_serializing_if = "crate::SearchOptions::is_default")]
    pub search_options: crate::SearchOptions,
    /// The order of rows, first key first. Empty keeps the source's
    /// order.
    pub sort: Vec<SortKey>,
    /// The columns rows are grouped by, outermost first.
    pub group_by: Vec<ColumnId>,
    /// Figures worked out per group and over all rows.
    pub aggregates: Vec<Aggregate>,
    /// Which groups are open. In a tree, a row with children is open
    /// when the path holding its ID alone, `[Value::Ref(id)]`, is.
    pub expanded: Expansion,
    /// Shows the rows as a tree by a column holding each row's parent.
    pub tree: Option<TreeSpec>,
    /// Summarises the rows kept as a pivot (`grid_query::pivot`).
    pub pivot: Option<crate::PivotSpec>,
}

/// Rows shown as a tree: each row under the row its parent column
/// names, by ID (`Value::Ref`). A row whose parent is empty, not among
/// the rows, or itself is a root; in a loop of parents, one link is
/// cut and its row is a root. Siblings follow the
/// query's sort; a row the filter or search keeps brings its
/// ancestors with it, and only kept rows are counted.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TreeSpec {
    /// The column holding each row's parent, of type `Ref`.
    pub parent: ColumnId,
}
