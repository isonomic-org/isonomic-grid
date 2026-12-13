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
        if line.trim_start().starts_with('#') || line.trim().is_empty() {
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
fn it_starts_nightly_by_hand_and_on_a_release_pull_request_only() {
    let workflow = read(".github/workflows/grid-qa.yml");
    assert_eq!(keys(&workflow, "on"), ["workflow_dispatch", "pull_request", "schedule"]);
    // Never on a branch outside this repository, and only for a release's
    // pull request: every other one skips the job.
    assert!(!workflow.contains("pull_request_target"));
    assert!(workflow.contains("github.event_name != 'pull_request' ||"));
    assert!(workflow.contains("startsWith(github.head_ref, 'release/')"));
    assert!(
        workflow.contains("github.event.pull_request.head.repo.full_name == github.repository")
    );
    let top = keys(&workflow, "");
    for key in ["name", "on", "permissions", "concurrency", "jobs"] {
        assert_eq!(top.iter().filter(|k| *k == key).count(), 1, "top-level {key}");
    }
    assert_eq!(keys(&workflow, "jobs"), ["ui-qa"]);
}

#[test]
fn it_calls_the_shared_workflow_at_a_full_commit() {
    let workflow = read(".github/workflows/grid-qa.yml");
    let at = workflow.find("/ui-qa-shared.yml@").expect("the shared workflow is called");
    let commit: String = workflow[at + "/ui-qa-shared.yml@".len()..]
        .chars()
        .take_while(char::is_ascii_hexdigit)
        .collect();
    assert_eq!(commit.len(), 40, "a full commit, not a branch or tag");
}

#[test]
fn it_runs_on_linux_and_windows_and_macos_when_asked_with_no_keys() {
    let workflow = read(".github/workflows/grid-qa.yml");
    for system in ["linux", "windows"] {
        assert!(workflow.contains(&format!("{system}: true")), "{system}: true");
    }
    // macOS costs about ten times as much: a release's pull request, or a
    // run by hand with the box checked, never the nightly one.
    assert!(
        workflow
            .contains("macos: ${{ github.event_name == 'pull_request' || inputs.macos == true }}")
    );
    assert!(workflow.contains("      macos:\n        description:"));
    assert!(workflow.contains("        default: false"));
    // A public repository's runs pass no keys and run no extra steps.
    assert!(!workflow.contains("secrets"));
    assert!(!workflow.contains("extra-command"));
}

#[test]
fn no_command_holds_an_expression() {
    // Values reach commands through the environment only, so a name
    // typed by hand cannot become part of a command.
    for path in [".github/workflows/grid-qa.yml"] {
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
            for key in ["run:", "command:"] {
                if let Some(rest) = trimmed.strip_prefix(key) {
                    let rest = rest.trim();
                    assert!(
                        !rest.contains("${{"),
                        "{path}:{}: an expression in a command",
                        number + 1
                    );
                    if rest == "|" || rest == ">-" {
                        block = Some(indent);
                    }
                }
            }
        }
    }
}

#[test]
fn the_scripts_it_runs_are_there() {
    let workflow = read(".github/workflows/grid-qa.yml");
    for script in ["qa/ci/run.sh", "qa/ci/test_plan.py"] {
        assert!(workflow.contains(script), "{script} is not run");
    }
    for script in ["qa/ci/plan.sh", "qa/ci/run.sh", "qa/ci/test_plan.py"] {
        assert!(root().join(script).is_file(), "{script} is missing");
    }
    let run = read("qa/ci/run.sh");
    assert!(run.contains("--example e2e"));
    assert!(root().join("crates/grid-gpui/examples/e2e/main.rs").is_file());
    assert!(run.contains("qa/ci/look.sh"));
}
