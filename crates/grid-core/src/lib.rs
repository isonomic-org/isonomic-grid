// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Values, typed columns, the columnar table, the view query and the
//! data source contract.
//!
//! This crate is headless and never panics on input.

mod column;
mod condition;
pub mod limits;
mod query;
mod rows;
mod rule;
mod source;
mod table;
mod text;
mod tree;
mod value;

pub use column::{Column, ColumnId, ColumnSpec, ColumnType, Format};
pub use condition::{
    ColumnFilter, Condition, ConditionKind, DatePreset, FilterContext, conditions_for, span,
};
pub use query::{
    Aggregate, AggregateFn, Compare, Direction, Expansion, Filter, SortKey, ViewQuery,
};
pub use rule::{Invalid, Rule, validate, validate_edits};
pub use source::{
    Capabilities, Change, Count, DataSource, Edit, FetchRequest, Page, PageRequest, PageRow,
    SourceError,
};
pub use table::{Limits, RowId, Table};
pub use text::TextColumn;
pub use tree::FilterTree;
pub use value::{Decimal, Value, compare, fold};
