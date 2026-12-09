// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! What a grid shows of a table, saved: columns, widths, pins, the
//! view query, the filters and where the user was. An app keeps
//! several per table as named views.

use serde::{Deserialize, Serialize};

use crate::{ColumnFilter, ColumnId, FilterTree, RowId, ViewQuery};

/// One shown column and its width.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ColumnLayout {
    /// The column.
    pub column: ColumnId,
    /// Its width, in rems.
    pub width: f32,
}

/// A cell held by row ID and column ID, so it is found again whatever
/// the order of the rows.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CellRef {
    /// The row.
    pub row: RowId,
    /// The column.
    pub column: ColumnId,
}

/// A grid's view of a table, as plain data that serializes.
///
/// Every field has a default, so a view saved by an older version
/// reads in a newer one, and a field a newer version adds is left at
/// its default by an older one. A view is restored against the table
/// as it is then: columns it names that the table no longer has are
/// left out, and the restore says so.
#[derive(Clone, Debug, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct GridViewState {
    /// The columns shown, left to right, with their widths. Empty
    /// shows every column at its starting width.
    pub columns: Vec<ColumnLayout>,
    /// How many shown columns are pinned at the left.
    pub pinned_left: usize,
    /// How many shown columns are pinned at the right.
    pub pinned_right: usize,
    /// The sort, search, grouping, aggregates and open groups. Its
    /// filter is the one made of `column_filters` and `filter_tree`;
    /// a filter here with neither of them set is taken as the tree.
    pub query: ViewQuery,
    /// The conditions set from column menus.
    pub column_filters: Vec<ColumnFilter>,
    /// The filter set as a whole, by the filter builder or the host.
    pub filter_tree: Option<FilterTree>,
    /// The active cell, if it is kept.
    pub active: Option<CellRef>,
    /// On a grid on a pivot, the active cell's row by its keys, by which
    /// it is found again over the pivot laid out again, whatever the
    /// rows' IDs are then. `active` still names its column.
    pub active_pivot_row: Option<PivotRowRef>,
}

/// A row of a pivot shown in a grid, by what it is rather than its ID.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum PivotRowRef {
    /// A row group, by its keys from the outermost field down.
    Group(Vec<crate::Value>),
    /// The row of totals.
    Totals,
}

/// Something a saved view named that the table could not take, left
/// out when it was restored.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum Skipped {
    /// A column the table does not have.
    Column(ColumnId),
    /// A column filter, refused for this reason.
    ColumnFilter(ColumnId, String),
    /// The filter tree, refused for this reason.
    FilterTree(String),
    /// The query did not run over the table, for this reason; only its
    /// filter was kept. When the filter does not run either, each
    /// column filter and the filter tree are said as skipped too.
    Query(String),
    /// The active cell's row or column is not there.
    Active,
}

impl std::fmt::Display for Skipped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Column(id) => write!(f, "no column {}", id.as_str()),
            Self::ColumnFilter(id, why) => write!(f, "filter on {}: {why}", id.as_str()),
            Self::FilterTree(why) => write!(f, "filter: {why}"),
            Self::Query(why) => write!(f, "view: {why}"),
            Self::Active => f.write_str("the active cell is not there"),
        }
    }
}
