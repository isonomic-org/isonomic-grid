// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a view asks of a source besides its rows: a column's distinct
//! values for a filter menu, and the next cell that holds a text.
//! Both answer over the whole result, loaded or not.

use crate::{ColumnId, RowId, Value, ViewQuery};

/// A request for one column's distinct values with their counts.
#[derive(Clone, Debug, PartialEq)]
pub struct FacetRequest {
    /// The rows counted are those its filter and search keep; its
    /// sort, grouping and columns do not matter. A filter menu passes
    /// the view's filter with its own column's condition taken out, so
    /// that it counts what choosing in it would give.
    pub query: ViewQuery,
    /// The column whose values are counted.
    pub column: ColumnId,
    /// When not empty, keeps the text and choice values whose label
    /// holds it, ignoring case and accents. Other types are not
    /// narrowed by it.
    pub needle: String,
    /// The most values wanted. A source gives at most this many and at
    /// most [`crate::limits::MAX_FACET_VALUES`], and says when it left
    /// some out.
    pub limit: usize,
}

/// A column's distinct values with their counts, for a filter menu.
#[derive(Clone, Debug, PartialEq)]
pub struct Facet {
    /// Values in the column's ascending sort order, not-a-number
    /// after the numbers, each with its row count. Nulls are counted
    /// apart.
    pub values: Vec<(Value, usize)>,
    /// Rows whose cell is null.
    pub nulls: usize,
    /// Distinct non-null values among the rows, before the needle and
    /// the limit.
    pub distinct: usize,
    /// Whether values were left out past the limit.
    pub truncated: bool,
    /// Rows counted.
    pub rows: usize,
    /// The smallest and largest value, for numbers, dates, date-times
    /// and durations; null for other types or when there are none.
    pub min: Value,
    /// See `min`.
    pub max: Value,
}

/// Which way a find moves from its cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindStep {
    /// The first match after the cell, wrapping past the last to the
    /// first.
    Next,
    /// The last match before the cell, wrapping past the first to the
    /// last.
    Previous,
    /// The first match at the cell or after it, wrapping: where a find
    /// begins.
    Here,
}

/// A request for the next cell, in reading order, whose text holds a
/// needle: row by row through the query's result, and across the
/// columns named within a row.
#[derive(Clone, Debug, PartialEq)]
pub struct FindRequest {
    /// The rows looked through, in their order.
    pub query: ViewQuery,
    /// The columns looked in, in reading order.
    pub columns: Vec<ColumnId>,
    /// The text looked for, matched as search matches: ignoring case
    /// and accents, in text cells and choice labels. An empty needle
    /// finds nothing.
    pub needle: String,
    /// The cell to move from: a row's position in the result and a
    /// column's place in `columns`. `None` starts before the first
    /// cell, or after the last for [`FindStep::Previous`].
    pub from: Option<(usize, usize)>,
    /// Which way to move.
    pub step: FindStep,
}

/// One cell a find matched: by row ID and column ID, which outlast the
/// view, and by its place in the view it was found in.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FindMatch {
    /// The row.
    pub id: RowId,
    /// The column.
    pub column: ColumnId,
    /// Position among the view's rows, group rows included.
    pub row: usize,
    /// Position among the searched columns.
    pub column_at: usize,
}

/// What a source found for a [`FindRequest`].
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FindReply {
    /// The cell moved to; `None` when no cell holds the text.
    pub hit: Option<FindMatch>,
    /// Where the hit lies among every match, counting from one, if the
    /// source counts.
    pub ordinal: Option<usize>,
    /// How many cells hold the text, if the source counts.
    pub total: Option<usize>,
}
