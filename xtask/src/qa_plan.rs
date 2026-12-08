// Copyright 2026 Anud Inc.
// SPDX-License-Identifier: GPL-3.0-or-later

//! The grid QA workflow's shape, read as text: when it starts, that no
//! command holds an expression, and that the files it runs are there.

use std::path::{Path, PathBuf};

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap_or(Path::new(".")).to_owned()
}

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_else(|e| panic!("{path}: {e}"))
}

/// The keys at the top level, and those one level under `on` and `jobs`.
fn keys(text: &str, under: &str) -> Vec<String> {
    let mut inside = under.is_empty();
    let mut out = Vec::new();
    for line in text.lines() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let indent = line.len() - line.trim_start().len();
        if indent == 0 {
            inside = under.is_empty() || line.trim_end() == format!("{under}:");
            if under.is_empty() {
                out.push(
                    line.trim_end()
                        .trim_end_matches(':')
                        .split(':')
                        .next()
                        .unwrap_or("")
                        .to_owned(),
                );
            }
        } else if inside && !under.is_empty() && indent == 2 {
            out.push(line.trim().split(':').next().unwrap_or("").to_owned());
        }
    }
    out
}

#[test]
fn it_starts_nightly_and_by_hand_never_on_a_pull_request() {
    let workflow = read(".github/workflows/grid-qa.yml");
    assert_eq!(keys(&workflow, "on"), ["schedule", "workflow_dispatch"]);
    assert!(!workflow.contains("pull_request"));
    let top = keys(&workflow, "");
    for key in ["name", "on", "permissions", "concurrency", "env", "jobs"] {
        assert_eq!(top.iter().filter(|k| *k == key).count(), 1, "top-level {key}");
    }
    assert_eq!(keys(&workflow, "jobs"), ["plan", "hosted", "machines", "report"]);
}

#[test]
fn no_command_holds_an_expression() {
    // Values reach commands through the environment only, so a name
    // typed by hand cannot become part of a command.
    for path in [".github/workflows/grid-qa.yml", ".github/actions/extra-steps/action.yml"] {
        let text = read(path);
        let mut block: Option<usize> = None;
        for (number, line) in text.lines().enumerate() {
            let indent = line.len() - line.trim_start().len();
            let trimmed = line.trim_start().trim_start_matches("- ");
            if let Some(at) = block {
                if line.trim().is_empty() || indent > at {
                    assert!(
                        !line.contains("${{"),
                        "{path}:{}: an expression in a command",
                        number + 1
                    );
                    continue;
                }
                block = None;
            }
            if let Some(rest) = trimmed.strip_prefix("run:") {
                let rest = rest.trim();
                assert!(!rest.contains("${{"), "{path}:{}: an expression in a command", number + 1);
                if rest == "|" {
                    block = Some(indent);
                }
            }
        }
    }
}

#[test]
fn extra_steps_run_at_a_named_ref() {
    // The steps kept elsewhere run at the commit or tag a variable names,
    // never at whatever that repository holds at the time.
    let workflow = read(".github/workflows/grid-qa.yml");
    let uses = workflow.matches("uses: ./.github/actions/extra-steps").count();
    assert!(uses > 0);
    assert_eq!(workflow.matches("ref: ${{ vars.ISONOMIC_QA_EXTRA_REF }}").count(), uses);
    let action = read(".github/actions/extra-steps/action.yml");
    assert!(action.contains("fetch -q --depth 1 origin \"$ref\""));
    assert!(!action.contains("origin HEAD"));
}

#[test]
fn the_variables_it_reads_are_prefixed() {
    let workflow = read(".github/workflows/grid-qa.yml");
    for kind in ["vars.", "secrets."] {
        for (at, _) in workflow.match_indices(kind) {
            let name: String = workflow[at + kind.len()..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                .collect();
            assert!(name.starts_with("ISONOMIC_"), "{kind}{name}");
        }
    }
}

#[test]
fn the_scripts_it_runs_are_there() {
    let workflow = read(".github/workflows/grid-qa.yml");
    for script in ["qa/ci/plan.sh", "qa/ci/run.sh", "qa/ci/test_plan.py"] {
        assert!(workflow.contains(script), "{script} is not run");
        assert!(root().join(script).is_file(), "{script} is missing");
    }
    let run = read("qa/ci/run.sh");
    assert!(run.contains("--example e2e"));
    assert!(root().join("crates/grid-gpui/examples/e2e/main.rs").is_file());
    assert!(run.contains("qa/ci/look.sh"));
}
