// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every action the grid declares is driven by some test in a window:
//! pressed by one of its keys, or named. A new action without a test of
//! it fails here.

use std::fs;
use std::path::Path;

fn read_all(dir: &Path, out: &mut String) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            read_all(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs")
            && path.file_name().is_some_and(|name| name != "every_action_is_driven.rs")
        {
            out.push_str(&fs::read_to_string(&path).unwrap());
        }
    }
}

fn is_word(text: &str, word: &str) -> bool {
    text.match_indices(word).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let after = text[at + word.len()..].chars().next();
        !before.is_some_and(|c| c.is_alphanumeric() || c == '_')
            && !after.is_some_and(|c| c.is_alphanumeric() || c == '_')
    })
}

#[test]
fn every_action_has_a_test_that_drives_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let actions = fs::read_to_string(root.join("src/actions.rs")).unwrap();
    let mut tests = String::new();
    read_all(&root.join("tests"), &mut tests);
    read_all(&root.join("examples/e2e"), &mut tests);

    // The quoted keystrokes the tests press.
    let pressed: Vec<&str> =
        tests.split('"').skip(1).step_by(2).flat_map(|text| text.split_whitespace()).collect();

    // `KeyBinding::new("keys", Action` or `KeyBinding::new(secondary!("keys"), Action`.
    let mut bindings = Vec::new();
    for line in actions.lines() {
        let Some(rest) = line.trim().strip_prefix("KeyBinding::new(") else { continue };
        let secondary = rest.starts_with("secondary!(");
        let mut parts = rest.split('"');
        let (Some(_), Some(keys), Some(tail)) = (parts.next(), parts.next(), parts.next()) else {
            continue;
        };
        let action = tail.trim_start_matches(')').trim_start_matches(',').trim();
        let action: String = action.chars().take_while(|c| c.is_alphanumeric()).collect();
        let keys = if secondary { format!("secondary-{keys}") } else { keys.to_owned() };
        bindings.push((keys, action));
    }
    assert!(bindings.len() > 50, "the bindings were read: {}", bindings.len());

    // The actions declared in `actions!`.
    let start = actions.find("actions!(").expect("the action list");
    let end = start + actions[start..].find(']').expect("its end");
    let declared: Vec<&str> = actions[start..end]
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| word.chars().next().is_some_and(char::is_uppercase))
        .collect();
    assert!(declared.len() > 50, "the actions were read: {}", declared.len());

    let undriven: Vec<&str> = declared
        .iter()
        .copied()
        .filter(|action| {
            let by_key = bindings.iter().any(|(keys, bound)| {
                bound == action
                    && (pressed.contains(&keys.as_str())
                        || pressed.contains(&keys.replace("secondary", "ctrl").as_str())
                        || pressed.contains(&keys.replace("secondary", "cmd").as_str()))
            });
            !by_key && !is_word(&tests, action)
        })
        .collect();
    assert!(undriven.is_empty(), "actions no test presses or names: {undriven:?}");
}
