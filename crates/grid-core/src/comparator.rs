// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::Value;

/// A named way to order a column's values, in place of its type's
/// order. It is a pure function of two values that are neither null
/// nor not-a-number: those keep their place after the values whatever
/// the comparator says, and rows it calls equal stay in row ID order.
pub type Comparator = fn(&Value, &Value) -> Ordering;

/// The comparators a table knows, by name. A column names one with
/// [`ColumnSpec::comparator`](crate::ColumnSpec::comparator).
#[derive(Clone, Debug, Default)]
pub struct Comparators(BTreeMap<Arc<str>, Comparator>);

impl Comparators {
    /// No comparators.
    pub fn new() -> Self {
        Self::default()
    }

    /// Registers `comparator` under `name`, replacing one of the same
    /// name.
    pub fn register(&mut self, name: &str, comparator: Comparator) {
        self.0.insert(Arc::from(name), comparator);
    }

    /// The comparator registered under `name`.
    pub fn get(&self, name: &str) -> Option<Comparator> {
        self.0.get(name).copied()
    }

    /// The registered names, in order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.0.keys().map(|name| &**name)
    }

    /// Whether none is registered.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn by_length(a: &Value, b: &Value) -> Ordering {
        match (a, b) {
            (Value::Text(a), Value::Text(b)) => a.chars().count().cmp(&b.chars().count()),
            _ => Ordering::Equal,
        }
    }

    #[test]
    fn a_comparator_is_found_by_its_name() {
        let mut comparators = Comparators::new();
        assert!(comparators.is_empty());
        comparators.register("by length", by_length);
        let found = comparators.get("by length");
        assert!(found.is_some_and(|f| f(&Value::text("bb"), &Value::text("a")).is_gt()));
        assert!(comparators.get("other").is_none());
        assert_eq!(comparators.names().collect::<Vec<_>>(), ["by length"]);
    }
}
