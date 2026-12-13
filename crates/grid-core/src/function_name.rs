// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

use std::collections::BTreeSet;
use std::sync::Mutex;

use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// The longest name a function may be registered under, in bytes.
pub const MAX_FUNCTION_NAME_BYTES: usize = 128;

/// The most distinct function names a process keeps. Names are kept
/// for the life of the process so that a name is a plain copyable
/// value; past this many, a new name reads as the empty name, which
/// no function is registered under.
pub const MAX_FUNCTION_NAMES: usize = 4_096;

static NAMES: Mutex<BTreeSet<&'static str>> = Mutex::new(BTreeSet::new());

/// The name of a registered function, as a query holds it: a small
/// copyable value that compares, hashes and serializes as its text.
///
/// A name longer than [`MAX_FUNCTION_NAME_BYTES`], or a new name past
/// [`MAX_FUNCTION_NAMES`], becomes the empty name: never registered,
/// so a query holding it is refused as naming an unknown function.
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FunctionName(&'static str);

impl FunctionName {
    /// The name with this text.
    pub fn new(name: &str) -> Self {
        if name.len() > MAX_FUNCTION_NAME_BYTES {
            return Self("");
        }
        let mut names = NAMES.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        if let Some(kept) = names.get(name) {
            return Self(kept);
        }
        if names.len() >= MAX_FUNCTION_NAMES {
            return Self("");
        }
        let kept: &'static str = Box::leak(Box::from(name));
        names.insert(kept);
        Self(kept)
    }

    /// The name's text.
    pub fn as_str(self) -> &'static str {
        self.0
    }
}

impl std::fmt::Debug for FunctionName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        std::fmt::Debug::fmt(self.0, f)
    }
}

impl std::fmt::Display for FunctionName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.0)
    }
}

impl Serialize for FunctionName {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.0)
    }
}

impl<'de> Deserialize<'de> for FunctionName {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let name = std::borrow::Cow::<'de, str>::deserialize(deserializer)?;
        Ok(Self::new(&name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_name_is_its_text() {
        let a = FunctionName::new("app.median");
        assert_eq!(a, FunctionName::new("app.median"));
        assert_eq!(a.as_str(), "app.median");
        assert_eq!(format!("{a:?}"), "\"app.median\"");
        let json = serde_json::to_string(&a).unwrap_or_default();
        assert_eq!(json, "\"app.median\"");
        assert_eq!(serde_json::from_str::<FunctionName>(&json).ok(), Some(a));
    }

    #[test]
    fn a_name_too_long_is_the_empty_name() {
        let long = "x".repeat(MAX_FUNCTION_NAME_BYTES + 1);
        assert_eq!(FunctionName::new(&long).as_str(), "");
    }
}
