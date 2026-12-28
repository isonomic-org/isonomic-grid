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
///
/// ```
/// use grid_core::{GridViewState, ViewQuery};
///
/// // Nothing saved is the default view.
/// assert_eq!(serde_json::from_str::<GridViewState>("{}").unwrap(), GridViewState::default());
///
/// // A field this version does not know is skipped.
/// let saved = r#"{ "pinned_left": 1, "a_later_field": [1, 2] }"#;
/// let view: GridViewState = serde_json::from_str(saved).unwrap();
/// assert_eq!(view.pinned_left, 1);
/// assert_eq!(view.query, ViewQuery::default());
/// ```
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
    /// Columns whose two filter sections, a condition and a value list
    /// in `column_filters`, keep the rows either keeps; on the rest,
    /// rows both keep.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub column_any: Vec<ColumnId>,
    /// The active cell, if it is kept.
    pub active: Option<CellRef>,
    /// On a grid on a pivot, the active cell's row by its keys, by which
    /// it is found again over the pivot laid out again, whatever the
    /// rows' IDs are then. `active` still names its column.
    pub active_pivot_row: Option<PivotRowRef>,
    /// The selected ranges, oldest first, each by its two corners.
    /// Empty selects the active cell alone.
    pub selection: Vec<RangeRef>,
    /// How many rows are pinned at the top.
    pub pinned_top: usize,
    /// How many rows are pinned at the bottom.
    pub pinned_bottom: usize,
    /// The first row and column in the part of the view that scrolls,
    /// to scroll back to.
    pub scroll_anchor: Option<CellRef>,
    /// How much room the rows give their text.
    pub density: Density,
    /// Flex factors set over the columns' own, by column ID: a column
    /// here with a factor above zero shares the free width, one with
    /// zero is fixed at its saved width. Columns not here follow their
    /// declarations.
    #[serde(skip_serializing_if = "std::collections::BTreeMap::is_empty")]
    pub flex: std::collections::BTreeMap<ColumnId, f32>,
    /// Whether the columns are fitted to the grid's width each time it
    /// changes.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub fit_width: bool,
    /// The page shown and its size, while the view shows its rows a
    /// page at a time; `None` scrolls through all of them. A size out
    /// of bounds is held to them when restored, and a page past the
    /// last moves to the last.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pages: Option<crate::Pages>,
    /// Whether the filter row shows under the titles. Left out of the
    /// JSON when it does not.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub filter_row: bool,
    /// Rows given heights of their own, by ID, each in rems; a row not
    /// here is as tall as the rest.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub row_heights: Vec<(RowId, f32)>,
    /// The height, in rems, of every row not in `row_heights`, when one
    /// was set; `None` keeps the density's.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub row_rems: Option<f32>,
    /// The columns whose text wraps, by ID.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub wrapped: Vec<ColumnId>,
    /// Whether rows take the height their wrapped text needs.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub auto_row_heights: bool,
    /// Style rules over rows and cells, in the order they apply.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub style_rules: Vec<crate::StyleRule>,
    /// The column groups closed, by title. A title no group has does
    /// nothing.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub closed_groups: Vec<String>,
    /// The operator chosen for a column's control in the filter row,
    /// by column ID; a column not here tests by its control's first.
    /// An operator this version does not know is skipped when read.
    #[serde(
        skip_serializing_if = "std::collections::BTreeMap::is_empty",
        deserialize_with = "known_operators"
    )]
    pub filter_row_operators: std::collections::BTreeMap<ColumnId, crate::ConditionKind>,
}

/// Reads the filter row's operators, skipping any this version does
/// not know, so a view saved by a newer one still reads.
fn known_operators<'de, D>(
    reader: D,
) -> Result<std::collections::BTreeMap<ColumnId, crate::ConditionKind>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Read {
        Known(crate::ConditionKind),
        Other(serde::de::IgnoredAny),
    }
    let read = std::collections::BTreeMap::<ColumnId, Read>::deserialize(reader)?;
    Ok(read
        .into_iter()
        .filter_map(|(id, kind)| match kind {
            Read::Known(kind) => Some((id, kind)),
            Read::Other(_) => None,
        })
        .collect())
}

/// How much room a grid's rows give their text, above and below it.
/// Read capitalised or in lower case; a density this version does not
/// know reads as normal, so a view from a newer one still restores.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default, Serialize, Deserialize)]
#[non_exhaustive]
pub enum Density {
    /// Rows as tight as reads well, for many at once.
    #[serde(alias = "compact")]
    Compact,
    /// Rows with room to spare.
    #[serde(alias = "comfortable")]
    Comfortable,
    /// The rows' usual room.
    #[default]
    #[serde(alias = "normal", other)]
    Normal,
}

/// A selected range by its two corners: where it started and the end
/// that moves as it is extended.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RangeRef {
    /// Where the range started.
    pub anchor: CellRef,
    /// The end that moves.
    pub head: CellRef,
}

/// A row of a pivot shown in a grid, by what it is rather than its ID.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[non_exhaustive]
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
    /// A sort key on a column that cannot be sorted.
    SortKey(ColumnId),
    /// The active cell's row or column is not there.
    Active,
    /// A selected range's corner, or the cell scrolled to, is not
    /// there; that range or that scrolling is left out.
    Selection,
    /// A part of the query naming a function the table has not
    /// registered; that part is left out.
    Function(String),
}

impl std::fmt::Display for Skipped {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Column(id) => write!(f, "no column {}", id.as_str()),
            Self::ColumnFilter(id, why) => write!(f, "filter on {}: {why}", id.as_str()),
            Self::FilterTree(why) => write!(f, "filter: {why}"),
            Self::Query(why) => write!(f, "view: {why}"),
            Self::SortKey(id) => write!(f, "{} cannot be sorted", id.as_str()),
            Self::Active => f.write_str("the active cell is not there"),
            Self::Selection => f.write_str("part of the selection is not there"),
            Self::Function(name) => write!(f, "no function is registered as {name}"),
        }
    }
}
