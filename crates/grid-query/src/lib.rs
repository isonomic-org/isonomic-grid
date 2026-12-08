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

mod aggregate;
mod bitmap;
mod exec;
mod facet;
mod filter;
mod find;
mod keys;
mod memory;
mod radix;
pub mod semantics;
mod summary;

pub use aggregate::aggregate;
pub use bitmap::Bitmap;
pub use exec::{ViewResult, ViewRow, execute};
pub use facet::{Facet, facet, facet_over};
pub use filter::{matching, search};
pub use find::{FindMatch, Found, find};
pub use memory::MemorySource;
pub use summary::{Block, RowStatus, Summary, row_status, summarize};
