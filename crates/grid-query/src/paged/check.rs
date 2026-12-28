// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Whether a paged source can run a query: the stages it runs, the
//! named functions it runs and the comparators it sorts by.

use grid_core::{ColumnId, SourceError, ViewQuery};

use super::PagedRows;

impl PagedRows {
    /// Why the source cannot run a query, if it cannot.
    pub fn check(&self, query: &ViewQuery) -> Result<(), SourceError> {
        let can = self.source.capabilities();
        let refuse = |what| Err(SourceError::Unsupported(what));
        // A tree needs every row's parent: the source lays it out.
        if query.tree.is_some() && !can.tree {
            return refuse("tree data");
        }
        // A pivot is asked whole (`ask_pivot`), not as rows.
        if query.pivot.is_some() {
            return refuse("a pivot as rows");
        }
        if query.filter.is_some() && !can.filter {
            return refuse("filters");
        }
        if !query.search.trim().is_empty() && !can.search {
            return refuse("search");
        }
        if !query.search.trim().is_empty()
            && !query.search_options.is_default()
            && !can.search_options
        {
            return refuse("search options");
        }
        if !query.sort.is_empty() && !can.sort {
            return refuse("sorting");
        }
        if !query.group_by.is_empty() && !can.group {
            return refuse("grouping");
        }
        if !query.aggregates.is_empty() && !can.aggregate {
            return refuse("aggregates");
        }
        // A named function goes to the source only if it runs it.
        let mut names = Vec::new();
        if let Some(filter) = &query.filter {
            grid_core::function_names(filter, &mut names);
        }
        names.extend(query.aggregates.iter().filter_map(|aggregate| match aggregate.function {
            grid_core::AggregateFn::Named(name) => Some(name.as_str()),
            _ => None,
        }));
        if let Some(name) = names.into_iter().find(|name| !self.source.pushes_down(name)) {
            return Err(SourceError::UnknownFunction(name.to_owned()));
        }
        // A sort by a column with a comparator, only if the source
        // sorts by it.
        let schema = self.source.schema();
        let find = |id: &ColumnId| schema.iter().find(|spec| spec.id == *id);
        for key in &query.sort {
            let Some(spec) = find(&key.column) else { continue };
            let read = spec.sort_by.as_ref().and_then(find).unwrap_or(spec);
            if let Some(name) =
                read.comparator.as_deref().filter(|name| !self.source.sorts_by(name))
            {
                return Err(SourceError::UnknownFunction(name.to_owned()));
            }
        }
        Ok(())
    }
}
