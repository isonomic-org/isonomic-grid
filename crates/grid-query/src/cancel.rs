// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stopping a query that is no longer wanted.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use grid_core::{Limits, SourceError, Table, ViewQuery};

/// A flag that stops a query between its stages: once set by any
/// holder of a copy, [`execute_until`](crate::execute_until) gives up
/// at its next stage. It starts unset and is never unset again.
#[derive(Clone, Debug, Default)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    /// A flag not set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the flag, for every copy.
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    /// Whether the flag is set.
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Whether a table can answer a query, without running it: what
/// [`execute`](crate::execute) refuses, it refuses, and what it runs,
/// this accepts. It runs the query over an empty table of the same
/// columns, since every refusal depends on the columns and the query,
/// never on the rows.
pub fn check(table: &Table, query: &ViewQuery) -> Result<(), SourceError> {
    let specs = table.specs().to_vec();
    let columns = specs.len().max(Limits::default().columns);
    let mut empty = Table::with_limits(specs, Limits { columns, ..Limits::default() });
    empty.set_comparators(table.comparators().clone());
    empty.set_functions(table.functions().clone());
    crate::execute(&empty, query).map(drop)
}
