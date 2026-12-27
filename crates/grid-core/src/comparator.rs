// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::cmp::Ordering;
use std::collections::BTreeMap;
use std::sync::Arc;

use crate::{SourceError, Value};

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
    /// name. [`Comparators::try_register`] refuses a name taken instead.
    pub fn register(&mut self, name: &str, comparator: Comparator) {
        self.0.insert(Arc::from(name), comparator);
    }

    /// Registers `comparator` under `name`, refusing a name already
    /// taken (the first registration stays), an empty one and one
    /// longer than [`crate::MAX_FUNCTION_NAME_BYTES`], as
    /// [`crate::Functions`] refuses its names.
    pub fn try_register(&mut self, name: &str, comparator: Comparator) -> Result<(), SourceError> {
        if name.is_empty() || name.len() > crate::MAX_FUNCTION_NAME_BYTES {
            return Err(SourceError::Refused("a comparator's name is empty or too long"));
        }
        if self.0.contains_key(name) {
            return Err(SourceError::Refused("a comparator of this name is registered already"));
        }
        self.0.insert(Arc::from(name), comparator);
        Ok(())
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

    fn reversed(a: &Value, b: &Value) -> Ordering {
        by_length(b, a)
    }

    #[test]
    fn a_second_comparator_under_a_name_is_refused() {
        let mut comparators = Comparators::new();
        assert!(comparators.try_register("by length", by_length).is_ok());
        let again = comparators.try_register("by length", reversed);
        assert!(matches!(again, Err(SourceError::Refused(_))));
        // The first stays.
        let found = comparators.get("by length").unwrap();
        assert!(found(&Value::text("bb"), &Value::text("a")).is_gt());
        assert!(comparators.try_register("", by_length).is_err());
        let long = "x".repeat(crate::MAX_FUNCTION_NAME_BYTES + 1);
        assert!(comparators.try_register(&long, by_length).is_err());
        // Replacing stays possible, as in 1.0.
        comparators.register("by length", reversed);
        assert!(
            comparators.get("by length").unwrap()(&Value::text("bb"), &Value::text("a")).is_lt()
        );
    }
}
