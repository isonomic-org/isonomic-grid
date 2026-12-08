// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The filter a filter builder makes: groups joined by "all" or "any",
//! nested to any depth the limits allow, with column conditions at the
//! leaves.
//!
//! The tree keeps its conditions as conditions, not as the filter
//! they stand for, so a relative date in it is measured again when the
//! view's day changes. A place in the tree is a path of indices from
//! the root; every edit names one and is refused, never panics, when
//! the path leads nowhere.

use serde::{Deserialize, Serialize};

use crate::limits::MAX_FILTER_DEPTH;
use crate::{ColumnFilter, ColumnSpec, Condition, Filter, FilterContext, SourceError};

/// One node of a built filter.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub enum FilterTree {
    /// Rows that pass every part (`any: false`) or some part
    /// (`any: true`). An empty group keeps every row.
    Group {
        /// Whether some part is enough.
        any: bool,
        /// The group's nodes.
        parts: Vec<FilterTree>,
    },
    /// One column's condition.
    Rule(ColumnFilter),
    /// A filter given whole, as a host sets it.
    Filter(Filter),
}

impl Default for FilterTree {
    fn default() -> Self {
        Self::Group { any: false, parts: Vec::new() }
    }
}

impl FilterTree {
    /// The node at `path`, if there is one.
    pub fn at(&self, path: &[usize]) -> Option<&FilterTree> {
        match path.split_first() {
            None => Some(self),
            Some((first, rest)) => match self {
                Self::Group { parts, .. } => parts.get(*first)?.at(rest),
                _ => None,
            },
        }
    }

    fn at_mut(&mut self, path: &[usize]) -> Option<&mut FilterTree> {
        match path.split_first() {
            None => Some(self),
            Some((first, rest)) => match self {
                Self::Group { parts, .. } => parts.get_mut(*first)?.at_mut(rest),
                _ => None,
            },
        }
    }

    /// How many levels the filter built from the tree can nest at
    /// most, counted no further than one past the limit. A rule counts
    /// as deep as its condition can build (`Condition::depth`), so a
    /// lone `Equals` is one level and a lone `Between` two.
    pub fn depth(&self) -> usize {
        self.depth_within(MAX_FILTER_DEPTH + 1)
    }

    fn depth_within(&self, cap: usize) -> usize {
        match self {
            _ if cap == 0 => 0,
            Self::Group { parts, .. } => {
                1 + parts.iter().map(|part| part.depth_within(cap - 1)).max().unwrap_or(0)
            }
            Self::Rule(rule) => rule.condition.depth().min(cap),
            Self::Filter(filter) => {
                (1..=cap).find(|levels| !filter.deeper_than(*levels)).unwrap_or(cap)
            }
        }
    }

    /// Adds `node` at the end of the group at `path`. Returns the new
    /// node's path, or `None` (and changes nothing) when `path` is not
    /// a group or the tree would nest deeper than the limit.
    pub fn push(&mut self, path: &[usize], node: FilterTree) -> Option<Vec<usize>> {
        if path.len() + 1 + node.depth() > MAX_FILTER_DEPTH {
            return None;
        }
        match self.at_mut(path)? {
            Self::Group { parts, .. } => {
                parts.push(node);
                let mut at = path.to_vec();
                at.push(parts.len() - 1);
                Some(at)
            }
            _ => None,
        }
    }

    /// Removes the node at `path` and returns it. The root cannot be
    /// removed.
    pub fn remove(&mut self, path: &[usize]) -> Option<FilterTree> {
        let (last, parent) = path.split_last()?;
        match self.at_mut(parent)? {
            Self::Group { parts, .. } if *last < parts.len() => Some(parts.remove(*last)),
            _ => None,
        }
    }

    /// Replaces the node at `path`. Refused when the path leads
    /// nowhere or the tree would nest deeper than the limit.
    pub fn replace(&mut self, path: &[usize], node: FilterTree) -> bool {
        if path.len() + node.depth() > MAX_FILTER_DEPTH {
            return false;
        }
        match self.at_mut(path) {
            Some(slot) => {
                *slot = node;
                true
            }
            None => false,
        }
    }

    /// Sets whether the group at `path` keeps rows that pass any part
    /// rather than all of them.
    pub fn set_any(&mut self, path: &[usize], to: bool) -> bool {
        match self.at_mut(path) {
            Some(Self::Group { any, .. }) => {
                *any = to;
                true
            }
            _ => false,
        }
    }

    /// Every rule, with its path, in reading order.
    pub fn rules(&self) -> Vec<(Vec<usize>, &ColumnFilter)> {
        fn walk<'a>(
            node: &'a FilterTree,
            path: &mut Vec<usize>,
            out: &mut Vec<(Vec<usize>, &'a ColumnFilter)>,
        ) {
            match node {
                FilterTree::Group { parts, .. } => {
                    for (index, part) in parts.iter().enumerate() {
                        path.push(index);
                        walk(part, path, out);
                        path.pop();
                    }
                }
                FilterTree::Rule(rule) => out.push((path.clone(), rule)),
                FilterTree::Filter(_) => {}
            }
        }
        let mut out = Vec::new();
        walk(self, &mut Vec::new(), &mut out);
        out
    }

    /// The filter the tree stands for over columns declared by
    /// `specs`, with relative dates measured from `context`. `None`
    /// when it keeps every row. A rule on an unknown column, a
    /// condition its type does not offer, a value of another type, a
    /// relative date with no context, or a tree nested deeper than the
    /// limit is refused.
    pub fn to_filter(
        &self,
        specs: &[ColumnSpec],
        context: Option<&FilterContext>,
    ) -> Result<Option<Filter>, SourceError> {
        if self.depth() > MAX_FILTER_DEPTH {
            return Err(SourceError::Limit("filter depth"));
        }
        self.build(specs, context)
    }

    fn build(
        &self,
        specs: &[ColumnSpec],
        context: Option<&FilterContext>,
    ) -> Result<Option<Filter>, SourceError> {
        match self {
            Self::Group { any, parts } => {
                // Every part is checked, even past one that keeps every
                // row, so that a bad rule is refused wherever it is.
                let mut built = Vec::with_capacity(parts.len());
                let mut keeps_all = false;
                for part in parts {
                    match part.build(specs, context)? {
                        Some(filter) => built.push(filter),
                        None => keeps_all = true,
                    }
                }
                Ok(match built.len() {
                    // "Any" with a part that keeps every row keeps
                    // every row; "all" passes over such a part.
                    _ if *any && keeps_all => None,
                    0 => None,
                    1 => built.pop(),
                    _ if *any => Some(Filter::Any(built)),
                    _ => Some(Filter::All(built)),
                })
            }
            Self::Rule(rule) => rule_filter(rule, specs, context).map(Some),
            Self::Filter(filter) => Ok(Some(filter.clone())),
        }
    }
}

/// One rule as a filter, refusing a relative date before the view's
/// day is known.
pub(crate) fn rule_filter(
    rule: &ColumnFilter,
    specs: &[ColumnSpec],
    context: Option<&FilterContext>,
) -> Result<Filter, SourceError> {
    let spec =
        specs.iter().find(|spec| spec.id == rule.column).ok_or(SourceError::UnknownColumn)?;
    match (context, &rule.condition) {
        (None, Condition::Within(_)) => {
            Err(SourceError::Unsupported("relative dates before the view's day is set"))
        }
        (Some(context), _) => rule.to_filter(spec, context),
        // Only relative dates read the context.
        (None, _) => {
            rule.to_filter(spec, &FilterContext { today: 0, utc_offset_minutes: 0, week_start: 0 })
        }
    }
}
