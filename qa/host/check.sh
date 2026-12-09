#!/usr/bin/env bash
# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later
#
# Checks that a host following INTEGRATION.md builds one copy of the
# component library: the host in qa/host pins the grid's revision and
# patches the library's earlier address to it.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
root="$here/../.."
rev_of() { grep -o 'rev = "[0-9a-f]\{40\}"' "$1" | head -1 | cut -d'"' -f2; }
grid_rev="$(rev_of "$root/crates/ui/Cargo.toml")"
host_rev="$(rev_of "$here/Cargo.toml")"
if [ "$grid_rev" != "$host_rev" ]; then
  echo "qa/host/Cargo.toml pins $host_rev; the grid is at $grid_rev: move both revisions in it" >&2
  exit 1
fi
copies="$(cargo tree --manifest-path "$here/Cargo.toml" -e normal --prefix none \
  | grep '^isonomic-ui v' | sed 's/ (\*)$//' | sort -u)"
count="$(printf '%s\n' "$copies" | grep -c . || true)"
if [ "$count" != 1 ]; then
  printf 'expected one copy of the component library, found %s:\n%s\n' "$count" "$copies" >&2
  exit 1
fi
echo "one copy of the component library: $copies"
