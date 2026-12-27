// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Filters and aggregations registered by name, so a query names them
//! and never holds a closure.

use std::collections::BTreeMap;

use crate::{AggregateFn, ColumnType, Compare, FunctionName, SourceError, Value};

/// A registered filter's test: whether a cell, never null, passes
/// with the filter's parameters. It must be pure and deterministic.
pub type FilterTest = fn(&Value, &[Value]) -> bool;

/// A registered aggregation: the figure over a group's values, nulls
/// and not-a-number already left out, in row order. It must be pure
/// and deterministic.
pub type AggregationRun = fn(&[Value]) -> Value;

/// The type a registered filter's parameter must have.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum ParamType {
    /// The type of the column tested.
    Column,
    /// Text.
    Text,
    /// A value of this column type.
    Is(ColumnType),
    /// Any value.
    Any,
}

impl ParamType {
    fn accepts(self, column: ColumnType, value: &Value) -> bool {
        match self {
            Self::Column => !value.is_null() && column.accepts(value),
            Self::Text => matches!(value, Value::Text(_)),
            Self::Is(ty) => !value.is_null() && ty.accepts(value),
            Self::Any => true,
        }
    }
}

/// How a filter is worked out: a built-in comparison, or an app's test.
#[derive(Clone, Copy, Debug)]
pub(crate) enum FilterKind {
    Compare(Compare),
    Between,
    IsNull,
    App(FilterTest),
}

/// A filter registered by name.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct FilterEntry {
    /// The label a filter menu shows, its accessible name too.
    pub label: String,
    /// The column types it tests; empty means every type.
    pub applies_to: Vec<ColumnType>,
    /// The types of its parameters, in order.
    pub params: Vec<ParamType>,
    pub(crate) kind: FilterKind,
}

impl FilterEntry {
    /// An app's filter: `test` decides each non-null cell given the
    /// parameters, which are checked against `params` first.
    pub fn new(
        label: &str,
        applies_to: &[ColumnType],
        params: &[ParamType],
        test: FilterTest,
    ) -> Self {
        Self {
            label: label.to_owned(),
            applies_to: applies_to.to_vec(),
            params: params.to_vec(),
            kind: FilterKind::App(test),
        }
    }

    fn builtin(label: &str, params: &[ParamType], kind: FilterKind) -> Self {
        Self { label: label.to_owned(), applies_to: Vec::new(), params: params.to_vec(), kind }
    }

    /// The app's test, or `None` for a built-in.
    pub fn test(&self) -> Option<FilterTest> {
        match self.kind {
            FilterKind::App(test) => Some(test),
            _ => None,
        }
    }

    /// Whether the filter can test a column of this type.
    pub fn applies(&self, ty: ColumnType) -> bool {
        self.applies_to.is_empty() || self.applies_to.contains(&ty)
    }
}

/// How an aggregation is worked out.
#[derive(Clone, Copy, Debug)]
pub(crate) enum AggregationKind {
    Builtin(AggregateFn),
    App(AggregationRun),
}

/// An aggregation registered by name.
#[derive(Clone, Debug)]
#[non_exhaustive]
pub struct AggregationEntry {
    /// The label a menu shows.
    pub label: String,
    /// The column types it works over; empty means every type.
    pub applies_to: Vec<ColumnType>,
    pub(crate) kind: AggregationKind,
}

impl AggregationEntry {
    /// An app's aggregation over the column types given.
    pub fn new(label: &str, applies_to: &[ColumnType], run: AggregationRun) -> Self {
        Self {
            label: label.to_owned(),
            applies_to: applies_to.to_vec(),
            kind: AggregationKind::App(run),
        }
    }

    /// The built-in function it stands for, if it is one.
    pub fn builtin(&self) -> Option<AggregateFn> {
        match self.kind {
            AggregationKind::Builtin(function) => Some(function),
            AggregationKind::App(_) => None,
        }
    }

    /// The app's function, or `None` for a built-in.
    pub fn run(&self) -> Option<AggregationRun> {
        match self.kind {
            AggregationKind::App(run) => Some(run),
            AggregationKind::Builtin(_) => None,
        }
    }

    /// Whether the aggregation works over a column of this type.
    pub fn applies(&self, ty: ColumnType) -> bool {
        self.applies_to.is_empty() || self.applies_to.contains(&ty)
    }
}

/// The filters and aggregations a table knows, by name. [`Functions::new`]
/// holds the built-ins under stable names ([`Functions::BUILTIN_FILTERS`],
/// [`Functions::BUILTIN_AGGREGATIONS`]); an app adds its own at start-up,
/// best under a name of its own such as `app.median`. A name is taken
/// once: a second registration under it is refused.
#[derive(Clone, Debug)]
pub struct Functions {
    filters: BTreeMap<FunctionName, FilterEntry>,
    aggregations: BTreeMap<FunctionName, AggregationEntry>,
    derived: BTreeMap<FunctionName, crate::DerivedEntry>,
}

impl Default for Functions {
    fn default() -> Self {
        Self::new()
    }
}

const ONE: &[ParamType] = &[ParamType::Column];

/// The choices a cell and a parameter hold, both kept in option order.
fn both<'a>(cell: &'a Value, params: &'a [Value]) -> Option<(&'a [u32], &'a [u32])> {
    match (cell, params.first()?) {
        (Value::Choices(cell), Value::Choices(wanted)) => Some((cell, wanted)),
        _ => None,
    }
}

fn has_all_of(cell: &Value, params: &[Value]) -> bool {
    both(cell, params).is_some_and(|(cell, wanted)| wanted.iter().all(|w| cell.contains(w)))
}

fn has_any_of(cell: &Value, params: &[Value]) -> bool {
    both(cell, params).is_some_and(|(cell, wanted)| wanted.iter().any(|w| cell.contains(w)))
}

fn has_none_of(cell: &Value, params: &[Value]) -> bool {
    both(cell, params).is_some_and(|(cell, wanted)| !wanted.iter().any(|w| cell.contains(w)))
}
const TEXT: &[ParamType] = &[ParamType::Text];

impl Functions {
    /// The built-in filters' names, each the comparison of the same
    /// meaning in [`Compare`], with `between` (at least the first
    /// parameter and at most the second) and `is_null`.
    pub const BUILTIN_FILTERS: [&'static str; 15] = [
        "eq",
        "ne",
        "lt",
        "le",
        "gt",
        "ge",
        "contains",
        "starts_with",
        "ends_with",
        "eq_ignoring_case",
        "contains_exact",
        "starts_with_exact",
        "ends_with_exact",
        "between",
        "is_null",
    ];

    /// The built-in filters on a column of several choices, each given
    /// the choices to look for as one value of the column's type:
    /// `has_all_of` keeps a cell holding every one, `has_any_of` a cell
    /// holding at least one, and `has_none_of` a cell holding none (a
    /// null cell fails each, as it fails any app's filter).
    pub const CHOICE_FILTERS: [&'static str; 3] = ["has_all_of", "has_any_of", "has_none_of"];

    /// The built-in aggregations' names, each the [`AggregateFn`] of
    /// the same meaning.
    pub const BUILTIN_AGGREGATIONS: [&'static str; 7] =
        ["count", "count_values", "count_distinct", "sum", "average", "min", "max"];

    /// The built-ins only.
    pub fn new() -> Self {
        use Compare as C;
        let mut filters = BTreeMap::new();
        let compares = [
            ("eq", "Equals", C::Eq, ONE),
            ("ne", "Does not equal", C::Ne, ONE),
            ("lt", "Less than", C::Lt, ONE),
            ("le", "At most", C::Le, ONE),
            ("gt", "Greater than", C::Gt, ONE),
            ("ge", "At least", C::Ge, ONE),
            ("contains", "Contains", C::Contains, TEXT),
            ("starts_with", "Starts with", C::StartsWith, TEXT),
            ("ends_with", "Ends with", C::EndsWith, TEXT),
            ("eq_ignoring_case", "Equals, ignoring case", C::EqIgnoringCase, TEXT),
            ("contains_exact", "Contains exactly", C::ContainsExact, TEXT),
            ("starts_with_exact", "Starts with exactly", C::StartsWithExact, TEXT),
            ("ends_with_exact", "Ends with exactly", C::EndsWithExact, TEXT),
        ];
        for (name, label, compare, params) in compares {
            let entry = FilterEntry::builtin(label, params, FilterKind::Compare(compare));
            filters.insert(FunctionName::new(name), entry);
        }
        let between = FilterEntry::builtin("Between", &[ParamType::Column; 2], FilterKind::Between);
        filters.insert(FunctionName::new("between"), between);
        filters.insert(
            FunctionName::new("is_null"),
            FilterEntry::builtin("Is null", &[], FilterKind::IsNull),
        );
        let choices: [(&str, &str, FilterTest); 3] = [
            ("has_all_of", "Has all of", has_all_of),
            ("has_any_of", "Has any of", has_any_of),
            ("has_none_of", "Has none of", has_none_of),
        ];
        for (name, label, test) in choices {
            let entry = FilterEntry::new(label, &[ColumnType::Choices], ONE, test);
            filters.insert(FunctionName::new(name), entry);
        }
        let mut aggregations = BTreeMap::new();
        let builtins = [
            ("count", "Count", AggregateFn::Count),
            ("count_values", "Count values", AggregateFn::CountValues),
            ("count_distinct", "Count distinct", AggregateFn::CountDistinct),
            ("sum", "Sum", AggregateFn::Sum),
            ("average", "Average", AggregateFn::Average),
            ("min", "Min", AggregateFn::Min),
            ("max", "Max", AggregateFn::Max),
        ];
        for (name, label, function) in builtins {
            let entry = AggregationEntry {
                label: label.to_owned(),
                applies_to: Vec::new(),
                kind: AggregationKind::Builtin(function),
            };
            aggregations.insert(FunctionName::new(name), entry);
        }
        Self { filters, aggregations, derived: BTreeMap::new() }
    }

    fn free(&self, name: &str) -> Result<FunctionName, SourceError> {
        if name.is_empty() || name.len() > crate::MAX_FUNCTION_NAME_BYTES {
            return Err(SourceError::Refused("a function's name is empty or too long"));
        }
        let key = FunctionName::new(name);
        if key.as_str().is_empty() {
            return Err(SourceError::Limit("function names"));
        }
        let taken = self.filters.contains_key(&key)
            || self.aggregations.contains_key(&key)
            || self.derived.contains_key(&key);
        if taken {
            return Err(SourceError::Refused("a function of this name is registered already"));
        }
        Ok(key)
    }

    /// Registers a filter under `name`. A name already taken, by a
    /// filter or an aggregation, is refused, as is an empty name or
    /// one longer than [`crate::MAX_FUNCTION_NAME_BYTES`].
    pub fn register_filter(&mut self, name: &str, entry: FilterEntry) -> Result<(), SourceError> {
        let key = self.free(name)?;
        self.filters.insert(key, entry);
        Ok(())
    }

    /// Registers an aggregation under `name`, refused as
    /// [`Functions::register_filter`] refuses.
    pub fn register_aggregation(
        &mut self,
        name: &str,
        entry: AggregationEntry,
    ) -> Result<(), SourceError> {
        let key = self.free(name)?;
        self.aggregations.insert(key, entry);
        Ok(())
    }

    /// Registers a derivation for derived columns under `name`,
    /// refused as [`Functions::register_filter`] refuses.
    pub fn register_derived(
        &mut self,
        name: &str,
        entry: crate::DerivedEntry,
    ) -> Result<(), SourceError> {
        let key = self.free(name)?;
        self.derived.insert(key, entry);
        Ok(())
    }

    /// The derivation registered under `name`.
    pub fn derived(&self, name: &str) -> Option<&crate::DerivedEntry> {
        self.derived.get(&FunctionName::new(name))
    }

    /// The filter registered under `name`.
    pub fn filter(&self, name: &str) -> Option<&FilterEntry> {
        self.filters.get(&FunctionName::new(name))
    }

    /// The aggregation registered under `name`.
    pub fn aggregation(&self, name: &str) -> Option<&AggregationEntry> {
        self.aggregations.get(&FunctionName::new(name))
    }

    /// The filters' names and entries, by name.
    pub fn filters(&self) -> impl Iterator<Item = (&'static str, &FilterEntry)> {
        self.filters.iter().map(|(name, entry)| (name.as_str(), entry))
    }

    /// The aggregations' names and entries, by name.
    pub fn aggregations(&self) -> impl Iterator<Item = (&'static str, &AggregationEntry)> {
        self.aggregations.iter().map(|(name, entry)| (name.as_str(), entry))
    }

    /// The filters that can test a column of type `ty`, for a filter
    /// menu: name and label.
    pub fn filters_for(&self, ty: ColumnType) -> Vec<(&'static str, &str)> {
        self.filters()
            .filter(|(_, entry)| entry.applies(ty))
            .map(|(name, entry)| (name, entry.label.as_str()))
            .collect()
    }

    /// Checks a named filter's use: the name is registered, the column
    /// type is one it tests, and the parameters are as many as it
    /// declares and of their types.
    pub fn check_filter(
        &self,
        name: &str,
        ty: ColumnType,
        params: &[Value],
    ) -> Result<&FilterEntry, SourceError> {
        let entry = self.filter(name).ok_or_else(|| unknown(name))?;
        if !entry.applies(ty) {
            return Err(misuse(name, "does not test a column of this type"));
        }
        if params.len() != entry.params.len() {
            return Err(misuse(name, "takes another number of parameters"));
        }
        if !entry.params.iter().zip(params).all(|(want, value)| want.accepts(ty, value)) {
            return Err(misuse(name, "has a parameter of the wrong type"));
        }
        Ok(entry)
    }

    /// Checks a named aggregation's use over a column of type `ty`.
    pub fn check_aggregation(
        &self,
        name: &str,
        ty: ColumnType,
    ) -> Result<&AggregationEntry, SourceError> {
        let entry = self.aggregation(name).ok_or_else(|| unknown(name))?;
        if !entry.applies(ty) {
            return Err(misuse(name, "does not work over a column of this type"));
        }
        Ok(entry)
    }

    /// The filter a built-in named filter stands for, over `column`;
    /// `None` for an app's filter. The parameters must have passed
    /// [`Functions::check_filter`].
    pub fn expand(
        entry: &FilterEntry,
        column: &crate::ColumnId,
        params: &[Value],
    ) -> Option<crate::Filter> {
        use crate::Filter;
        let is = |compare, value: &Value| Filter::Is {
            column: column.clone(),
            compare,
            value: value.clone(),
        };
        match (entry.kind, params) {
            (FilterKind::Compare(compare), [value]) => Some(is(compare, value)),
            (FilterKind::Between, [low, high]) => {
                Some(Filter::All(vec![is(Compare::Ge, low), is(Compare::Le, high)]))
            }
            (FilterKind::IsNull, _) => Some(Filter::IsNull { column: column.clone() }),
            // A built-in with the wrong parameters keeps no rows.
            (FilterKind::Compare(_) | FilterKind::Between, _) => Some(Filter::Any(Vec::new())),
            (FilterKind::App(_), _) => None,
        }
    }
}

impl Functions {
    /// The first function `filter` names, at any depth, that is not
    /// registered here.
    pub fn first_unknown<'a>(&self, filter: &'a crate::Filter) -> Option<&'a str> {
        let mut names = Vec::new();
        names_in(filter, &mut names);
        names.into_iter().find(|name| self.filter(name).is_none())
    }
}

/// Adds the names of the functions `filter` names, at any depth, to
/// `out`, in the order they appear.
pub fn names_in<'a>(filter: &'a crate::Filter, out: &mut Vec<&'a str>) {
    use crate::Filter;
    match filter {
        Filter::All(parts) | Filter::Any(parts) => parts.iter().for_each(|p| names_in(p, out)),
        Filter::Not(inner) => names_in(inner, out),
        Filter::Named { name, .. } => out.push(name),
        _ => {}
    }
}

fn unknown(name: &str) -> SourceError {
    SourceError::UnknownFunction(name.to_owned())
}

fn misuse(name: &str, why: &'static str) -> SourceError {
    SourceError::FunctionMisuse(name.to_owned(), why)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn odd(value: &Value, _: &[Value]) -> bool {
        matches!(value, Value::Int(n) if n % 2 != 0)
    }

    #[test]
    fn a_name_is_registered_once() {
        let mut functions = Functions::new();
        let between = FilterEntry::new("Between", &[], &[ParamType::Column; 2], |_, _| true);
        assert!(functions.register_filter("between", between.clone()).is_err());
        assert!(functions.register_filter("app.between", between.clone()).is_ok());
        assert!(functions.register_filter("app.between", between).is_err());
        let first = AggregationEntry::new("First", &[], |values| {
            values.first().cloned().unwrap_or(Value::Null)
        });
        assert!(functions.register_aggregation("app.between", first.clone()).is_err());
        assert!(functions.register_aggregation("", first).is_err());
    }

    #[test]
    fn every_builtin_is_registered() {
        let functions = Functions::new();
        for name in Functions::BUILTIN_FILTERS {
            assert!(functions.filter(name).is_some(), "{name}");
        }
        for name in Functions::BUILTIN_AGGREGATIONS {
            assert!(functions.aggregation(name).is_some_and(|e| e.builtin().is_some()), "{name}");
        }
    }

    #[test]
    fn a_use_is_checked() {
        let mut functions = Functions::new();
        let entry = FilterEntry::new("Odd", &[ColumnType::Int], &[], odd);
        assert!(functions.register_filter("app.odd", entry).is_ok());
        assert!(functions.check_filter("app.odd", ColumnType::Int, &[]).is_ok());
        let wrong_type = functions.check_filter("app.odd", ColumnType::Text, &[]);
        assert!(matches!(wrong_type, Err(SourceError::FunctionMisuse(..))));
        let too_many = functions.check_filter("app.odd", ColumnType::Int, &[Value::Int(1)]);
        assert!(too_many.is_err());
        let unknown = functions.check_filter("app.even", ColumnType::Int, &[]);
        assert_eq!(unknown.err(), Some(SourceError::UnknownFunction("app.even".into())));
        let bad =
            functions.check_filter("between", ColumnType::Int, &[Value::text("a"), Value::Int(2)]);
        assert!(bad.is_err());
        assert!(functions.filters_for(ColumnType::Int).contains(&("app.odd", "Odd")));
        assert!(!functions.filters_for(ColumnType::Text).contains(&("app.odd", "Odd")));
    }
}
