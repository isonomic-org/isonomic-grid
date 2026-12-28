// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The query pipeline over an in-memory table: filter, search, sort,
//! group, aggregate, flatten; and what filter menus, find and the
//! status bar read from it: facets, found cells and summaries.
//!
//! Semantics every executor shares: nulls sort last in both
//! directions; not-a-number sorts after numbers and before nulls;
//! ties break by row ID; text search ignores case and accents;
//! aggregates skip nulls.
//!
//! # Example
//!
//! [`MemorySource`] answers a [`grid_core::ViewQuery`] over a table and
//! takes edits all or nothing. [`MemorySource::view`] gives the whole
//! result, cached until the table or the query changes; the
//! [`grid_core::DataSource`] calls give one window at a time.
//! [`PagedRows`] is the window a view keeps over a source that
//! answers later (a [`grid_core::PagedSource`]): the rows shown are
//! fetched in blocks and kept within a budget.
//!
//! ```
//! use grid_core::*;
//! use grid_query::{MemorySource, ViewRow};
//!
//! let mut table = Table::new(vec![
//!     ColumnSpec::new("name", "Name", ColumnType::Text),
//!     ColumnSpec::new("team", "Team", ColumnType::Text),
//!     ColumnSpec::new("score", "Score", ColumnType::Int),
//! ]);
//! for (name, team, score) in [("Ada", "core", 9), ("Bo", "web", 4), ("Cy", "core", 7)] {
//!     table.push(&[Value::text(name), Value::text(team), Value::Int(score)])?;
//! }
//! let mut source = MemorySource::new(table);
//!
//! // Filter, then sort: the rows shown, by ID.
//! let query = ViewQuery {
//!     filter: Some(Filter::Is {
//!         column: ColumnId::new("score"),
//!         compare: Compare::Gt,
//!         value: Value::Int(5),
//!     }),
//!     sort: vec![SortKey { column: ColumnId::new("score"), direction: Direction::Descending }],
//!     ..Default::default()
//! };
//! let view = source.view(&query)?;
//! assert_eq!(view.matched, 2);
//! // Not grouped, so every row shown is a data row.
//! let ViewRow::Data { id: first, .. } = view.rows[0] else {
//!     panic!("a data row first, not {:?}", view.rows[0]);
//! };
//!
//! // Edit by row ID; the change says how to undo it.
//! let changes = source.apply(&[Edit::SetCell {
//!     row: first,
//!     column: ColumnId::new("score"),
//!     value: Value::Int(1),
//! }])?;
//! assert_eq!(source.view(&query)?.matched, 1);
//! source.apply(&Change::undo_all(&changes))?;
//! assert_eq!(source.view(&query)?.matched, 2);
//!
//! // Group with a sum per group, fetched one level at a time.
//! let grouped = ViewQuery {
//!     group_by: vec![ColumnId::new("team")],
//!     aggregates: vec![Aggregate { column: ColumnId::new("score"), function: AggregateFn::Sum }],
//!     ..Default::default()
//! };
//! let page = source.fetch(&FetchRequest::new(grouped, Vec::new(), PageRequest::Range(0..10)))?;
//! assert_eq!(
//!     page.rows[0],
//!     PageRow::Group { key: Value::text("core"), count: 2, aggregates: vec![Value::Int(16)] },
//! );
//! # Ok::<(), SourceError>(())
//! ```

#![warn(missing_docs)]

mod aggregate;
mod bitmap;
mod cancel;
mod comparator_check;
mod exec;
mod facet;
mod filter;
mod find;
mod hybrid;
mod keys;
mod memory;
mod paged;
pub mod pattern;
mod pivot;
mod radix;
mod row_filter;
mod schema_edit;
mod search;
pub mod semantics;
mod stages;
mod summary;
mod text_order;
mod text_test;
mod tree;

pub use aggregate::{aggregate, rollup};
pub use bitmap::Bitmap;
pub use cancel::{Cancel, Progress, Stage, check};
pub use comparator_check::{ComparatorFault, column_comparator_faults, comparator_faults};
pub use exec::{ViewResult, ViewRow, execute, execute_until};
pub use facet::{facet, facet_for, facet_over};
pub use filter::matching;
pub use find::{Found, find, find_step, value_holds};
pub use grid_core::{Facet, FindMatch};
pub use grid_core::{HeaderSpan, PivotResult, PivotRow};
pub use hybrid::{EngineStage, HybridConfig, HybridSource, SortFidelity, Split, split};
pub use memory::MemorySource;
pub use paged::{
    Answer, DelayedSource, MAX_RETRY_MS, PagedConfig, PagedGroup, PagedRow, PagedRows, Polled,
    Settled, SubscribeConfig,
};
pub use pivot::pivot;
pub use row_filter::RowFilter;
pub use search::{search, search_problem, search_with, search_words};
pub use stages::StageRuns;
pub use summary::{Block, RowStatus, Summary, row_status, summarize};
pub use tree::TreeNode;
