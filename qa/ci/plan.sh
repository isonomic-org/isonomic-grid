#!/usr/bin/env bash
# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later
#
# The grid QA workflow's plan: which scenarios, and on which machines.
# Prints the job outputs (scenarios, hosted, machines) on standard output
# and one summary line on standard error.
#
#   ISONOMIC_QA_EVENT       schedule or workflow_dispatch
#   ISONOMIC_QA_SCENARIOS   by hand: scenario names, or "all" (the default)
#   ISONOMIC_QA_HOSTED      by hand: true adds GitHub's Linux and Windows machines
#   ISONOMIC_QA_MACHINES    the machines to run on, as plan.py reads them
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
plan() { "${ISONOMIC_QA_PYTHON:-python3}" -I "$here/plan.py" "$@"; }

[ "${ISONOMIC_QA_EVENT:-}" = workflow_dispatch ] || export ISONOMIC_QA_SCENARIOS=all
scenarios=$(plan scenarios)
machines=$(plan machines)
# GitHub's own machine stands in for a system with no machine listed; by
# hand, "hosted" adds both. GitHub's macOS machines are never used.
hosted=()
if [ "${ISONOMIC_QA_HOSTED:-}" = true ] || ! grep -q '"os": "linux"' <<< "$machines"; then
  hosted+=('"ubuntu-latest"')
fi
if [ "${ISONOMIC_QA_HOSTED:-}" = true ] || ! grep -q '"os": "windows"' <<< "$machines"; then
  hosted+=('"windows-latest"')
fi
hosted_json="[$(IFS=,; echo "${hosted[*]-}")]"
echo "scenarios=$scenarios"
echo "hosted=$hosted_json"
echo "machines=$machines"
echo "scenarios=$scenarios hosted=$hosted_json machines=$machines" >&2
