// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Values, typed columns, the columnar table, the view query and the
//! data source contract.
//!
//! This crate is headless and never panics on input: a bad value, an
//! unknown row or a limit reached comes back as a [`SourceError`].
//!
//! # The parts
//!
//! - [`ColumnSpec`] declares a column: its [`ColumnId`], title,
//!   [`ColumnType`], display [`Format`], choices and [`Rule`]s.
//! - [`Table`] holds rows in memory, one typed vector per column. Each
//!   row has a [`RowId`] that is stable and never reused.
//! - [`ViewQuery`] is everything a view asks of its data: columns,
//!   [`Filter`], search, [`SortKey`]s, grouping, [`Aggregate`]s and
//!   [`Expansion`]. It is plain data and serializes; a saved view holds
//!   one in a [`GridViewState`].
//! - [`DataSource`] is where rows come from. `grid_query::MemorySource`
//!   is the in-memory one; a remote service implements the same trait.
//!   [`Edit`]s go in all or nothing and [`Change`]s come out; a
//!   change's [`Change::inverse`] is the edit that undoes it.
//! - [`PagedSource`] is the same contract for rows that take time to
//!   fetch: requests are started, and answers collected later.
//! - [`ColumnFilter`] and [`Condition`] are what a column's filter menu
//!   sets; [`FilterTree`] nests them in "all" and "any" groups.
//! - [`GridViewState`] is a grid's whole view saved: the columns shown
//!   with their widths and pins, the query, the filters and the active
//!   cell.
//!
//! # Example
//!
//! ```
//! use grid_core::*;
//!
//! let mut table = Table::new(vec![
//!     ColumnSpec::new("name", "Name", ColumnType::Text),
//!     ColumnSpec::new("age", "Age", ColumnType::Int).rule(Rule::AtLeast(Value::Int(0))),
//! ]);
//! let ada = table.push(&[Value::text("Ada"), Value::Int(36)])?;
//! table.push(&[Value::text("Grace"), Value::Int(85)])?;
//!
//! // Cells are set by row ID, and a value of the wrong type is refused.
//! table.set(ada, 1, &Value::Int(37))?;
//! assert_eq!(table.get(0, 1), Value::Int(37));
//! assert!(table.set(ada, 1, &Value::text("old")).is_err());
//!
//! // Rules are checked before an edit reaches a source.
//! let edit = Edit::SetCell { row: ada, column: ColumnId::new("age"), value: Value::Int(-1) };
//! assert!(validate_edits(table.specs(), &[edit]).is_err());
//!
//! // A view is plain data, and round-trips through JSON.
//! let query = ViewQuery {
//!     filter: Some(Filter::Is {
//!         column: ColumnId::new("age"),
//!         compare: Compare::Ge,
//!         value: Value::Int(40),
//!     }),
//!     sort: vec![SortKey { column: ColumnId::new("name"), direction: Direction::Ascending }],
//!     ..Default::default()
//! };
//! let saved = serde_json::to_string(&query).unwrap();
//! assert_eq!(serde_json::from_str::<ViewQuery>(&saved).unwrap(), query);
//!
//! // A column menu's condition becomes a filter for the column's type.
//! let context = FilterContext { today: 20_000, utc_offset_minutes: 0, week_start: 0 };
//! let filter = ColumnFilter::new("name", Condition::StartsWith("gr".into()))
//!     .to_filter(&table.specs()[0], &context)?;
//! assert!(matches!(filter, Filter::Is { compare: Compare::StartsWith, .. }));
//! # Ok::<(), SourceError>(())
//! ```

#![warn(missing_docs)]

mod bound;
mod civil;
mod column;
mod comparator;
mod condition;
mod derived;
mod function_name;
mod functions;
mod grid_row;
mod groups;
pub mod limits;
mod lookup;
mod natural;
mod pages;
mod paging;
mod pivot;
mod query;
mod rows;
mod rule;
mod schema;
mod search;
mod sizing;
mod source;
mod style_rule;
mod table;
mod text;
mod tree;
mod value;
mod view_state;

pub use bound::{Binding, BoundRows, BoundUpdate};
pub use column::{Column, ColumnId, ColumnSpec, ColumnType, Format};
pub use comparator::{Comparator, Comparators};
pub use condition::{
    ColumnFilter, Condition, ConditionKind, DatePreset, FilterContext, conditions_for, span,
};
pub use derived::{DeriveFn, DeriveSetFn, Derived, DerivedEntry};
pub use function_name::{FunctionName, MAX_FUNCTION_NAME_BYTES, MAX_FUNCTION_NAMES};
pub use functions::{
    AggregationEntry, AggregationRun, FilterEntry, FilterTest, Functions, ParamType,
    names_in as function_names,
};
pub use grid_row::{
    CellValue, ChoiceText, GridRow, RowError, choice_field, choice_value, choices_field,
    choices_value,
};
pub use groups::{OpenGroups, path_hash};
pub use lookup::{Facet, FacetRequest, FindMatch, FindReply, FindRequest, FindStep};
pub use natural::natural_cmp;
pub use pages::{MAX_PAGE_SIZE, MIN_PAGE_SIZE, PAGE_SIZES, Pages, page_sizes};
pub use paging::{Immediate, PagedSource, RequestId, SourceReply, SourceRequest, SubscribeRequest};
pub use pivot::{
    HeaderSpan, MAX_PIVOT_CELLS, MAX_PIVOT_COLUMNS, MAX_PIVOT_FIELDS, PivotColumn, PivotField,
    PivotOrder, PivotResult, PivotRow, PivotSpec, PivotTotals,
};
pub use query::{
    Aggregate, AggregateFn, Compare, Direction, Expansion, Filter, SortKey, TreeSpec, ViewQuery,
};
pub use rule::{Invalid, Rule, validate, validate_edits};
pub use schema::{RetypePreview, convert_value, retyped_spec};
pub use search::SearchOptions;
pub use sizing::{
    ColumnSizing, DEFAULT_WIDTH_REMS, MAX_WIDTH_REMS, MIN_WIDTH_REMS, flex_factor, type_width,
};
pub use source::{
    Capabilities, Change, Count, DataSource, Edit, FetchRequest, Page, PageRequest, PageRow,
    SourceError, TreePlace,
};
pub use style_rule::{CellStyle, RuleScope, RuleWhen, StyleRule, StyleToken};
pub use table::{Limits, RowId, Table};
pub use text::TextColumn;
pub use tree::FilterTree;
pub use value::{Decimal, Value, compare, compare_whole_float, fold};
pub use view_state::{
    CellRef, ColumnLayout, Density, GridViewState, PivotRowRef, RangeRef, Skipped,
};
