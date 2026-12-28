// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Which stages of a query a source runs, and which the engine runs
//! over the source's rows once they are all loaded.

use grid_core::{Capabilities, ColumnSpec, ColumnType, Direction, ViewQuery};

/// A stage of a query the engine runs, as the source does not.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum EngineStage {
    /// The filter.
    Filter,
    /// The search.
    Search,
    /// The sort.
    Sort,
    /// The grouping.
    Group,
    /// The aggregates.
    Aggregate,
    /// The tree.
    Tree,
}

impl EngineStage {
    /// The stage in words, for a readout.
    pub fn label(self) -> &'static str {
        match self {
            Self::Filter => "filter",
            Self::Search => "search",
            Self::Sort => "sort",
            Self::Group => "grouping",
            Self::Aggregate => "aggregates",
            Self::Tree => "tree",
        }
    }
}

/// How a query is split between a source and the engine: decided once
/// for each query, and again when the source's capabilities change.
#[derive(Clone, Debug, PartialEq)]
#[non_exhaustive]
pub struct Split {
    /// What the source is asked: the whole query when the source runs
    /// all of it; else only the filter and search it runs, over every
    /// column, for the engine to load whole.
    pub source: ViewQuery,
    /// The stages the engine runs over the loaded rows, in order.
    /// Empty when the source runs the whole query.
    pub engine: Vec<EngineStage>,
    /// What the engine runs: the query without the stages the source
    /// ran.
    pub engine_query: ViewQuery,
}

impl Split {
    /// Whether the source runs the whole query.
    pub fn is_source_only(&self) -> bool {
        self.engine.is_empty()
    }

    /// The split in words, for a debug readout: "source: filter;
    /// engine: sort, grouping", or "source: all".
    pub fn readout(&self) -> String {
        if self.is_source_only() {
            return "source: all".to_owned();
        }
        let mut source = Vec::new();
        if self.source.filter.is_some() {
            source.push("filter");
        }
        if !self.source.search.trim().is_empty() {
            source.push("search");
        }
        let source = if source.is_empty() { "rows".to_owned() } else { source.join(", ") };
        let engine: Vec<&str> = self.engine.iter().map(|stage| stage.label()).collect();
        format!("source: {source}; engine: {}", engine.join(", "))
    }
}

/// How far a source's own sort follows the shared semantics.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SortFidelity {
    /// The source orders text as the view does (B21): case and accents
    /// folded, numbers in text by value. When not, a sort on a text or
    /// choice column is the engine's.
    pub text: bool,
    /// The source puts nulls last whichever way it sorts. When not, a
    /// sort with a descending key is the engine's.
    pub nulls_both_ways: bool,
}

impl Default for SortFidelity {
    fn default() -> Self {
        Self { text: true, nulls_both_ways: true }
    }
}

impl SortFidelity {
    /// A source that orders text its own way and nulls one way only.
    pub fn plain() -> Self {
        Self { text: false, nulls_both_ways: false }
    }
}

/// Splits `query` between a source that can do `can` (and runs the
/// named functions `pushes_down` says) and the engine.
pub fn split(
    query: &ViewQuery,
    can: Capabilities,
    schema: &[ColumnSpec],
    fidelity: SortFidelity,
    pushes_down: impl Fn(&str) -> bool,
) -> Split {
    let mut names = Vec::new();
    if let Some(filter) = &query.filter {
        grid_core::function_names(filter, &mut names);
    }
    let filter_here = query.filter.is_some() && can.filter && names.iter().all(|n| pushes_down(n));
    let searching = !query.search.trim().is_empty();
    let search_here =
        searching && can.search && (query.search_options.is_default() || can.search_options);
    let texty = |column: &grid_core::ColumnId| {
        (schema.iter().find(|spec| spec.id == *column)).is_some_and(|spec| {
            matches!(spec.ty, ColumnType::Text | ColumnType::Choice | ColumnType::Choices)
        })
    };
    let sort_elsewhere = !query.sort.is_empty()
        && (!can.sort
            || (!fidelity.text && query.sort.iter().any(|key| texty(&key.column)))
            || (!fidelity.nulls_both_ways
                && query.sort.iter().any(|key| key.direction == Direction::Descending)));
    let aggregate_names = query.aggregates.iter().any(|aggregate| {
        matches!(&aggregate.function, grid_core::AggregateFn::Named(name) if !pushes_down(name.as_str()))
    });
    let needs_engine = (query.filter.is_some() && !filter_here)
        || (searching && !search_here)
        || sort_elsewhere
        || (!query.group_by.is_empty() && !can.group)
        || (!query.aggregates.is_empty() && (!can.aggregate || aggregate_names))
        || (query.tree.is_some() && !can.tree);
    if !needs_engine {
        return Split { source: query.clone(), engine: Vec::new(), engine_query: query.clone() };
    }
    let mut source = ViewQuery::default();
    let mut engine_query = query.clone();
    let mut engine = Vec::new();
    if filter_here {
        source.filter = query.filter.clone();
        engine_query.filter = None;
    } else if query.filter.is_some() {
        engine.push(EngineStage::Filter);
    }
    if search_here {
        source.search = query.search.clone();
        source.search_options = query.search_options;
        engine_query.search = String::new();
        engine_query.search_options = Default::default();
    } else if searching {
        engine.push(EngineStage::Search);
    }
    // Once the engine loads the rows, it runs what follows the filter
    // and search, whatever the source could do.
    if !query.sort.is_empty() {
        engine.push(EngineStage::Sort);
    }
    if !query.group_by.is_empty() {
        engine.push(EngineStage::Group);
    }
    if !query.aggregates.is_empty() {
        engine.push(EngineStage::Aggregate);
    }
    if query.tree.is_some() {
        engine.push(EngineStage::Tree);
    }
    Split { source, engine, engine_query }
}
