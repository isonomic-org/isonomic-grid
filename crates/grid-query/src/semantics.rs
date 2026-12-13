// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The semantics every executor shares, stated as cases: a small
//! table, a query and what the result must be. The memory executor
//! passes them, and so must anything else that answers a `ViewQuery`.
//!
//! ```
//! let failures = grid_query::semantics::check(grid_query::execute);
//! assert!(failures.is_empty(), "{failures:#?}");
//! ```
//!
//! [`lookup_cases`] state what a filter menu's values and find must
//! be, for a source that answers them over rows not loaded:
//!
//! ```
//! use grid_query::{facet_for, find_step, execute};
//! let failures = grid_query::semantics::check_lookups(facet_for, |table, request| {
//!     find_step(table, &execute(table, &request.query)?.rows, request)
//! });
//! assert!(failures.is_empty(), "{failures:#?}");
//! ```

mod cases;
mod exact;
mod lookups;
mod search_cases;

use grid_core::{RowId, SourceError, Table, Value, ViewQuery};

use crate::{ViewResult, ViewRow};

pub use cases::cases;
pub use lookups::{Ask, Expected, LookupCase, check_lookups, lookup_cases};

/// The rule a case states.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Topic {
    /// Nulls sort last, ascending and descending.
    NullsInSorting,
    /// Not-a-number sorts after every number and before nulls.
    NotANumber,
    /// Ties break by row ID.
    Ties,
    /// Text orders without regard to case and accents.
    TextComparison,
    /// Search and "contains" ignore case and accents.
    TextSearch,
    /// Empty text and null are different values.
    EmptyAndNull,
    /// Integers and decimals are exact; floats follow a total order.
    Numbers,
    /// Dates and date-times order by the day and the instant.
    DatesAndTimes,
    /// Aggregates skip nulls; an aggregate of no values is null.
    Aggregates,
    /// Choices sort by the column's option order, not by label.
    Choices,
    /// Groups follow the grouping column's order; the null group is
    /// last.
    GroupOrder,
}

impl Topic {
    /// Every topic, in the order the specification gives them.
    pub const ALL: [Self; 11] = [
        Self::NullsInSorting,
        Self::NotANumber,
        Self::Ties,
        Self::TextComparison,
        Self::TextSearch,
        Self::EmptyAndNull,
        Self::Numbers,
        Self::DatesAndTimes,
        Self::Aggregates,
        Self::Choices,
        Self::GroupOrder,
    ];
}

/// What a case's result must be.
#[derive(Clone, Debug, PartialEq)]
pub enum Expect {
    /// The data rows shown, in order, as positions in the case's
    /// table.
    Rows(Vec<usize>),
    /// The aggregates over every matched row.
    Totals(Vec<Value>),
    /// The top-level groups in order: each one's key and row count.
    Groups(Vec<(Value, usize)>),
}

/// One rule as a table, a query and the result it must give.
#[derive(Clone, Debug)]
pub struct Case {
    /// A short name, unique among the cases.
    pub name: &'static str,
    /// The rule it shows.
    pub topic: Topic,
    /// The rows it runs on.
    pub table: Table,
    /// What it asks.
    pub query: ViewQuery,
    /// The answer it must get.
    pub expect: Expect,
}

impl Case {
    /// Why a result is not the one the case asks for, or `None` when
    /// it is.
    pub fn verdict(&self, result: &ViewResult) -> Option<String> {
        let (wanted, found) = match &self.expect {
            Expect::Rows(positions) => {
                let wanted: Vec<Option<RowId>> =
                    positions.iter().map(|position| self.table.row_id(*position)).collect();
                let found: Vec<Option<RowId>> = result
                    .rows
                    .iter()
                    .filter_map(|row| match row {
                        ViewRow::Data { id, .. } => Some(Some(*id)),
                        ViewRow::Group { .. } => None,
                    })
                    .collect();
                if result.matched != found.len() {
                    return Some(format!(
                        "{}: {} rows shown but {} reported as matched",
                        self.name,
                        found.len(),
                        result.matched
                    ));
                }
                (format!("{wanted:?}"), format!("{found:?}"))
            }
            Expect::Totals(wanted) => (format!("{wanted:?}"), format!("{:?}", result.totals)),
            Expect::Groups(wanted) => {
                let found: Vec<(Value, usize)> = result
                    .rows
                    .iter()
                    .filter_map(|row| match row {
                        ViewRow::Group { depth: 0, path, count, .. } => {
                            Some((path.last().cloned().unwrap_or(Value::Null), *count))
                        }
                        _ => None,
                    })
                    .collect();
                (format!("{wanted:?}"), format!("{found:?}"))
            }
        };
        (wanted != found).then(|| format!("{}: expected {wanted}, found {found}", self.name))
    }
}

/// Runs every case through an executor and returns one line per case
/// it gets wrong. An executor that refuses a case gets it wrong.
pub fn check(
    mut run: impl FnMut(&Table, &ViewQuery) -> Result<ViewResult, SourceError>,
) -> Vec<String> {
    cases()
        .iter()
        .filter_map(|case| match run(&case.table, &case.query) {
            Ok(result) => case.verdict(&result),
            Err(error) => Some(format!("{}: refused: {error}", case.name)),
        })
        .collect()
}
