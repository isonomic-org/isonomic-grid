// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Stopping a query that is no longer wanted.

use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU16, Ordering};

use grid_core::{Limits, SourceError, Table, ViewQuery};

/// A flag that stops a query between its stages: once set by any
/// holder of a copy, [`execute_until`](crate::execute_until) gives up
/// at its next stage. It starts unset and is never unset again. It
/// also carries how far the query has got ([`Cancel::progress`]), for
/// a view to show while it waits.
#[derive(Clone, Debug, Default)]
pub struct Cancel(Arc<Shared>);

#[derive(Debug, Default)]
struct Shared {
    stopped: AtomicBool,
    /// The stage, as `Stage as u8 + 1`; zero before the work starts.
    stage: AtomicU8,
    /// How much of the whole query is done, in thousandths.
    done: AtomicU16,
}

/// A stage of a query's work, in the order they run.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Stage {
    /// Testing each row against the filter and search.
    Filtering,
    /// Ordering the rows kept by the group columns and sort keys.
    Sorting,
    /// Making group rows, their figures, and the rows shown.
    Arranging,
}

impl Stage {
    /// The stage in a few words: "Filtering", "Sorting", "Arranging".
    pub fn label(self) -> &'static str {
        match self {
            Self::Filtering => "Filtering",
            Self::Sorting => "Sorting",
            Self::Arranging => "Arranging",
        }
    }
}

/// How far a query has got: the stage it is in, and how much of the
/// whole query is done, from 0 to 1. The fraction only grows.
#[derive(Clone, Copy, Debug, PartialEq)]
#[non_exhaustive]
pub struct Progress {
    /// The stage under way.
    pub stage: Stage,
    /// How much of the whole query is done, from 0 to 1.
    pub done: f32,
}

impl Cancel {
    /// A flag not set.
    pub fn new() -> Self {
        Self::default()
    }

    /// Sets the flag, for every copy.
    pub fn cancel(&self) {
        self.0.stopped.store(true, Ordering::Relaxed);
    }

    /// Whether the flag is set.
    pub fn is_cancelled(&self) -> bool {
        self.0.stopped.load(Ordering::Relaxed)
    }

    /// How far the query run with this flag has got; `None` before it
    /// starts.
    pub fn progress(&self) -> Option<Progress> {
        let stage = match self.0.stage.load(Ordering::Relaxed) {
            1 => Stage::Filtering,
            2 => Stage::Sorting,
            3 => Stage::Arranging,
            _ => return None,
        };
        let done = f32::from(self.0.done.load(Ordering::Relaxed)) / 1000.0;
        Some(Progress { stage, done })
    }

    /// Says the query is in `stage` with `done` of it done, from 0 to
    /// 1; a fraction below one said before is kept.
    pub(crate) fn report(&self, stage: Stage, done: f32) {
        let thousandths = (done.clamp(0.0, 1.0) * 1000.0) as u16;
        self.0.stage.store(stage as u8 + 1, Ordering::Relaxed);
        self.0.done.fetch_max(thousandths, Ordering::Relaxed);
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
