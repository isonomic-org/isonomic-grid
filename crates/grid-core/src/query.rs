// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use serde::{Deserialize, Serialize};

use crate::{ColumnId, Value};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Direction {
    Ascending,
    Descending,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct SortKey {
    pub column: ColumnId,
    pub direction: Direction,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Compare {
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    /// Text contains, ignoring case and accents.
    Contains,
    /// Text starts with, ignoring case and accents.
    StartsWith,
    /// Text ends with, ignoring case and accents.
    EndsWith,
}

impl Compare {
    /// Whether this test reads text rather than ordering values.
    pub fn is_textual(self) -> bool {
        matches!(self, Self::Contains | Self::StartsWith | Self::EndsWith)
    }
}

/// A filter expression. A comparison with a null cell is false;
/// `IsNull` is the only test a null passes.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum Filter {
    All(Vec<Filter>),
    Any(Vec<Filter>),
    Not(Box<Filter>),
    Is {
        column: ColumnId,
        compare: Compare,
        value: Value,
    },
    OneOf {
        column: ColumnId,
        values: Vec<Value>,
    },
    IsNull {
        column: ColumnId,
    },
    /// Null, or text with nothing in it. Empty text and null are
    /// different values; this is the one test that matches both.
    IsEmpty {
        column: ColumnId,
    },
}

impl Filter {
    /// The most filters nested inside one another, a limit on input.
    pub const MAX_DEPTH: usize = 16;

    /// How deeply the expression nests; a leaf is one.
    pub fn depth(&self) -> usize {
        match self {
            Self::All(parts) | Self::Any(parts) => {
                1 + parts.iter().map(Self::depth).max().unwrap_or(0)
            }
            Self::Not(inner) => 1 + inner.depth(),
            _ => 1,
        }
    }

    /// Every column the expression reads.
    pub fn columns(&self) -> Vec<&ColumnId> {
        match self {
            Self::All(parts) | Self::Any(parts) => parts.iter().flat_map(Self::columns).collect(),
            Self::Not(inner) => inner.columns(),
            Self::Is { column, .. }
            | Self::OneOf { column, .. }
            | Self::IsNull { column }
            | Self::IsEmpty { column } => vec![column],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum AggregateFn {
    /// Rows, nulls included.
    Count,
    /// Non-null cells.
    CountValues,
    Sum,
    Average,
    Min,
    Max,
    /// Distinct non-null values.
    CountDistinct,
    /// The first non-null value, in the view's order.
    First,
    /// The last non-null value, in the view's order.
    Last,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Aggregate {
    pub column: ColumnId,
    pub function: AggregateFn,
}

/// Which groups are open. Paths are group keys from the top level.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub enum Expansion {
    #[default]
    All,
    None,
    Only(Vec<Vec<Value>>),
    AllExcept(Vec<Vec<Value>>),
}

impl Expansion {
    pub fn is_open(&self, path: &[Value]) -> bool {
        match self {
            Self::All => true,
            Self::None => false,
            Self::Only(open) => open.iter().any(|p| p == path),
            Self::AllExcept(closed) => !closed.iter().any(|p| p == path),
        }
    }
}

/// Everything a view asks of its data, as plain serializable data: a
/// saved view, an agent's request and a remote fetch are all this.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
pub struct ViewQuery {
    /// The columns to return, in order. Empty means all.
    pub columns: Vec<ColumnId>,
    pub filter: Option<Filter>,
    /// Text every returned row must contain in some text column.
    pub search: String,
    pub sort: Vec<SortKey>,
    pub group_by: Vec<ColumnId>,
    pub aggregates: Vec<Aggregate>,
    pub expanded: Expansion,
}
