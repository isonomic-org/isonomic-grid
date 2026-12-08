#!/usr/bin/env bash
# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later
#
# One machine's grid QA run, the same on Linux, macOS and Windows (bash).
#
#   ISONOMIC_QA_SCENARIOS="sort edit"   only these scenarios; "all" or empty: every one
#   ISONOMIC_QA_REVIEWER=<program>      optional: looks at the marked frames (look.sh)
#   run.sh [out dir]                    default runs/grid/<UTC date>-<system>-<arch>
#
# 1. The tests: cargo test, the whole workspace.
# 2. The end-to-end run: every scenario of the grid's demo driven through
#    the window's input (cargo run -p grid-gpui --example e2e). With an
#    offscreen renderer each failure leaves a video under <out>/failures.
# 3. The looks: frames the run marked for a look by eye, given to the
#    reviewer when one is set up. Never changes the verdict.
#
# Writes <out>/status.md and one log per step. Exits non-zero when a step fails.
set -uo pipefail
root=$(cd "$(dirname "$0")/../.." && pwd)
cd "$root"

case "$(uname -s)" in
  Darwin) system=macos ;;
  Linux) system=linux ;;
  MINGW* | MSYS* | CYGWIN* | Windows_NT) system=windows ;;
  *) system=$(uname -s | tr '[:upper:]' '[:lower:]') ;;
esac
arch=$(uname -m)
out=${1:-runs/grid/$(date -u +%F)-$system-$arch}
out=$(mkdir -p "$out" && cd "$out" && pwd)

scenarios=$("${ISONOMIC_QA_PYTHON:-python3}" -I qa/ci/plan.py scenarios) || exit 2
sel=()
[ "$scenarios" = all ] || read -r -a sel <<< "$scenarios"

status=0
rows=()
step() { # name, log file, command...
  local name=$1 log=$2
  shift 2
  local start=$SECONDS
  echo "::group::$name"
  "$@" 2>&1 | tee "$out/$log"
  local rc=${PIPESTATUS[0]}
  echo "::endgroup::"
  local took=$((SECONDS - start))
  if [ "$rc" -eq 0 ]; then
    rows+=("| $name | pass | ${took}s |")
  else
    rows+=("| $name | **fail** (exit $rc) | ${took}s |")
    status=1
  fi
}

step "tests" tests.log cargo test --workspace --locked
step "end-to-end ($scenarios)" e2e.log \
  cargo run --locked -p grid-gpui --example e2e -- --out "$out/e2e" ${sel[@]+"${sel[@]}"}
step "looks" looks.log bash qa/ci/look.sh "$out/e2e"

{
  echo "Grid QA on $system-$arch, commit $(git rev-parse --short HEAD 2>/dev/null || echo unknown)."
  echo
  echo "| Step | Result | Time |"
  echo "| --- | --- | --- |"
  printf '%s\n' ${rows[@]+"${rows[@]}"}
  if [ -f "$out/e2e/status.md" ]; then
    echo
    cat "$out/e2e/status.md"
  fi
  if [ -f "$out/e2e/looks.md" ]; then
    echo
    cat "$out/e2e/looks.md"
  fi
} > "$out/status.md"
cat "$out/status.md"
exit "$status"
