// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! Every action the grid declares is driven by some test in a window:
//! pressed by one of its keys, or by its menu entry. A new action without a test of
//! it fails here.

use std::fs;
use std::path::Path;

/// Adds the lines of a file that do something: comments and `use` lines
/// name things without driving them.
fn read_code(path: &Path, out: &mut String) {
    for line in fs::read_to_string(path).unwrap().lines() {
        let line = line.trim_start();
        if !line.starts_with("//") && !line.starts_with("use ") && !line.starts_with("pub use ") {
            out.push_str(line);
            out.push('\n');
        }
    }
}

fn read_all(dir: &Path, out: &mut String) {
    for entry in fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            read_all(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs")
            && path.file_name().is_some_and(|name| name != "every_action_is_driven.rs")
        {
            read_code(&path, out);
        }
    }
}

/// The name at the start of some code.
fn name(code: &str) -> String {
    code.chars().take_while(|c| c.is_alphanumeric()).collect()
}

/// Reads each `KeyBinding::new("keys", Action` and
/// `KeyBinding::new(secondary!("keys"), Action` as its keys and action,
/// and gives back the code without them: binding a key does not press it.
fn take_bindings(code: &str, bindings: &mut Vec<(String, String)>) -> String {
    let mut chunks = code.split("KeyBinding::new(");
    let mut rest = chunks.next().unwrap_or_default().to_owned();
    for chunk in chunks {
        let secondary = chunk.trim_start().starts_with("secondary!(");
        let mut parts = chunk.splitn(3, '"');
        let (Some(_), Some(keys), Some(tail)) = (parts.next(), parts.next(), parts.next()) else {
            rest.push_str(chunk);
            continue;
        };
        let action = name(tail.trim_start_matches([')', ',', ' ', '\n']));
        let keys = if secondary { format!("secondary-{keys}") } else { keys.to_owned() };
        bindings.push((keys, action));
        rest.push_str(tail);
    }
    rest
}

/// Each entry of the menus as its label and action. A label is written
/// before its action, on its line or some lines above; an entry with a
/// label for one and another for many has both.
fn menu_entries(code: &str) -> Vec<(String, String)> {
    let mut entries = Vec::new();
    let mut chunks = code.split("Box::new(");
    let mut before = chunks.next().unwrap_or_default();
    for chunk in chunks {
        for label in before.split('"').skip(1).step_by(2) {
            entries.push((label.to_owned(), name(chunk)));
        }
        before = chunk;
    }
    entries
}

/// The labels given to `press_entry`, which presses an entry of the
/// menu. The same words elsewhere, as on a button, press no entry.
fn pressed_entries(tests: &str) -> Vec<&str> {
    let calls = tests.split("press_entry(").skip(1);
    calls.filter_map(|call| call.split(';').next()?.split('"').nth(1)).collect()
}

#[test]
fn every_action_has_a_test_that_drives_it() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut actions = String::new();
    read_code(&root.join("src/actions.rs"), &mut actions);
    let mut tests = String::new();
    read_all(&root.join("tests"), &mut tests);
    read_all(&root.join("examples/e2e"), &mut tests);

    // The grid's own keys, and those a test binds as a host would.
    let mut bindings = Vec::new();
    take_bindings(&actions, &mut bindings);
    assert!(bindings.len() > 50, "the bindings were read: {}", bindings.len());
    let tests = take_bindings(&tests, &mut bindings);

    // The quoted keystrokes the tests press: a quoted string counts only
    // when every word of it is a key some binding uses, so a message such
    // as "back up to the anchor" is not a press of "up".
    let vocabulary: std::collections::HashSet<&str> = bindings
        .iter()
        .flat_map(|(keys, _)| keys.split(['-', ' ']))
        .chain(["secondary", "ctrl", "cmd"])
        .collect();
    let pressed: Vec<&str> = tests
        .split('"')
        .skip(1)
        .step_by(2)
        .filter(|text| {
            text.split_whitespace()
                .filter(|word| *word != "\\")
                .all(|word| word.split('-').all(|k| vocabulary.contains(k)))
        })
        .flat_map(|text| text.split_whitespace())
        .collect();

    let mut menus = String::new();
    read_code(&root.join("src/menu.rs"), &mut menus);
    let entries = menu_entries(&menus);
    assert!(entries.len() > 25, "the menu was read: {}", entries.len());
    let labels = pressed_entries(&tests);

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
            let by_menu = entries
                .iter()
                .any(|(label, bound)| bound == action && labels.contains(&label.as_str()));
            !by_key && !by_menu
        })
        .collect();
    assert!(undriven.is_empty(), "actions no test presses by key or menu entry: {undriven:?}");
}
