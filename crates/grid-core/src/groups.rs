// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::cell::Cell;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::{Expansion, Value};

/// An [`Expansion`] made ready to answer for many groups: the paths
/// it lists are hashed once, so each group is looked up among the few
/// paths that share its hash instead of the whole list.
#[derive(Debug)]
pub struct OpenGroups<'a> {
    open_by_default: bool,
    listed: HashMap<u64, Vec<&'a [Value]>>,
    compared: Cell<usize>,
}

impl<'a> OpenGroups<'a> {
    /// Indexes the paths an expansion lists.
    pub fn new(expansion: &'a Expansion) -> Self {
        let (open_by_default, paths): (bool, &[Vec<Value>]) = match expansion {
            Expansion::All => (true, &[]),
            Expansion::None => (false, &[]),
            Expansion::Only(open) => (false, open),
            Expansion::AllExcept(closed) => (true, closed),
        };
        let mut listed: HashMap<u64, Vec<&[Value]>> = HashMap::with_capacity(paths.len());
        for path in paths {
            listed.entry(path_hash(path)).or_default().push(path);
        }
        Self { open_by_default, listed, compared: Cell::new(0) }
    }

    /// Whether the group at `path` is open; the same answer as
    /// [`Expansion::is_open`].
    pub fn is_open(&self, path: &[Value]) -> bool {
        let bucket = self.listed.get(&path_hash(path)).map_or(&[][..], Vec::as_slice);
        let mut listed = false;
        for candidate in bucket {
            self.compared.set(self.compared.get().saturating_add(1));
            if Value::same_path(candidate, path) {
                listed = true;
                break;
            }
        }
        listed != self.open_by_default
    }

    /// How many listed paths lookups have been compared with so far.
    /// It grows with the lookups, not with the lookups times the list.
    pub fn compared(&self) -> usize {
        self.compared.get()
    }
}

/// A hash of a group path that agrees with [`Value::same_path`]: every
/// not-a-number hashes alike, and so do both zeros.
fn path_hash(path: &[Value]) -> u64 {
    // A fixed hasher, so the same paths hash alike on every run.
    let mut state = DefaultHasher::new();
    path.len().hash(&mut state);
    for value in path {
        key_hash(value, &mut state);
    }
    state.finish()
}

fn key_hash(value: &Value, state: &mut DefaultHasher) {
    std::mem::discriminant(value).hash(state);
    match value {
        Value::Null => {}
        Value::Bool(v) => v.hash(state),
        Value::Int(v) | Value::DateTime(v) | Value::Duration(v) => v.hash(state),
        Value::Float(v) if v.is_nan() => {}
        // Both zeros are equal, so they hash as one.
        Value::Float(v) => (if *v == 0.0 { 0.0f64 } else { *v }).to_bits().hash(state),
        Value::Decimal(v) => v.hash(state),
        Value::Text(v) | Value::Json(v) | Value::Custom(v) => v.hash(state),
        Value::Date(v) => v.hash(state),
        Value::Choice(v) => v.hash(state),
        Value::Choices(v) => v.hash(state),
        Value::Ref(v) => v.hash(state),
        Value::Bytes(v) => v.hash(state),
    }
}
