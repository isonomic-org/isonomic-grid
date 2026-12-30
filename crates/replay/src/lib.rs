// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Read-only reference fixtures. No recorder or runtime is needed to run the tests.

use std::collections::BTreeSet;
use std::path::Path;

use serde::Deserialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

#[derive(Deserialize)]
struct Difference {
    id: String,
    reason: String,
    decided_in: String,
    actual: String,
}

#[derive(Deserialize)]
struct Policy {
    differences: Vec<Difference>,
}

fn digest(bytes: &[u8]) -> String {
    format!("{:x}", Sha256::digest(bytes))
}

fn read(area: &str, file: &str) -> String {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../corpus/reference");
    std::fs::read_to_string(root.join(area).join(file)).unwrap()
}

fn cases(area: &str) -> Vec<Value> {
    let text = read(area, "cases.jsonl");
    text.lines().map(|line| serde_json::from_str(line).unwrap()).collect()
}

fn policy(area: &str) -> Policy {
    toml::from_str(&read(area, "known-diffs.toml")).unwrap()
}

/// Verify the pinned recorder, case file, binding names and declared exceptions.
pub fn verify(area: &str, names: &[&str]) {
    let manifest: toml::Value = toml::from_str(&read(area, "manifest.toml")).unwrap();
    assert_eq!(manifest["schema"].as_integer(), Some(1));
    assert_eq!(manifest["area"].as_str(), Some(area));
    let lock = include_bytes!("../../../tools/reference-recorder/runtime.lock.json");
    assert_eq!(manifest["runtime_lock_sha256"].as_str().unwrap(), digest(lock));
    let pins: Value = serde_json::from_slice(lock).unwrap();
    for key in ["node", "icu", "cldr", "unicode"] {
        let version = pins[key].as_str().unwrap();
        assert_eq!(manifest[key].as_str(), Some(version), "{area}: {key}");
    }
    let file = &manifest["files"]["cases.jsonl"];
    let lines = read(area, "cases.jsonl");
    assert_eq!(file["sha256"].as_str().unwrap(), digest(lines.as_bytes()));
    let rows = cases(area);
    assert_eq!(file["count"].as_integer(), Some(rows.len() as i64));
    let mut previous = "";
    let mut ids = BTreeSet::new();
    for row in &rows {
        let id = row["id"].as_str().unwrap();
        assert!(id > previous, "unordered or duplicate case {id}");
        previous = id;
        ids.insert(id);
        assert!(names.contains(&row["fn"].as_str().unwrap()), "unbound case {id}");
        assert_ne!(row.get("ok").is_some(), row.get("throws").is_some(), "{id}");
        if let Some(error) = row.get("throws") {
            let name = error.as_str().unwrap();
            assert!(!name.trim().is_empty(), "empty error name for {id}");
        }
        assert!(row.get("input").is_some() && row["tags"].is_array(), "{id}");
    }
    let exceptions = policy(area).differences;
    assert!(exceptions.len() * 100 <= rows.len() * 15, "too many differences in {area}");
    for diff in exceptions {
        assert!(ids.remove(diff.id.as_str()), "missing or repeated exception {}", diff.id);
        assert!(!diff.reason.trim().is_empty() && !diff.decided_in.trim().is_empty());
    }
}

/// Bindings return the recorded JSON shape or the name of an expected error.
pub type Answer = Result<Value, String>;

pub fn run(area: &str, name: &str, binding: impl Fn(&Value) -> Answer) {
    let exceptions = policy(area).differences;
    let mut seen = false;
    for row in cases(area).iter().filter(|row| row["fn"] == name) {
        seen = true;
        let id = row["id"].as_str().unwrap();
        let expected = match row.get("ok") {
            Some(ok) => Ok(ok.clone()),
            None => Err(row["throws"].as_str().unwrap().to_owned()),
        };
        let actual = binding(&row["input"]);
        if let Some(diff) = exceptions.iter().find(|diff| diff.id == id) {
            assert_ne!(actual, expected, "stale exception {id}");
            let known: Value = serde_json::from_str(&diff.actual).unwrap();
            assert_eq!(actual, Ok(known), "changed exception {id}");
        } else {
            assert_eq!(actual, expected, "{area}/{id}");
        }
    }
    assert!(seen, "unused binding {name}");
}

/// Generate one manifest test and one test per named binding.
#[macro_export]
macro_rules! replay_fixtures {
    ($area:literal, $($name:ident => $binding:expr),+ $(,)?) => {
        #[test]
        fn manifest() {
            $crate::verify($area, &[$(stringify!($name)),+]);
        }
        $(
            #[test]
            fn $name() {
                $crate::run($area, stringify!($name), $binding);
            }
        )+
    };
}
