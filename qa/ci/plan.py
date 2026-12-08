#!/usr/bin/env python3
# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later
"""Pick what the grid QA workflow runs.

  plan.py machines             the machines named in ISONOMIC_QA_MACHINES
  plan.py scenarios            the scenarios named in ISONOMIC_QA_SCENARIOS

`machines` checks the variable and prints it as one line of JSON: a list of
`{"name": ..., "os": "linux" | "macos" | "windows", "labels": [...]}`. An
empty or missing variable is an empty list.

`scenarios` prints the names separated by spaces, or `all`. Names reach
other steps' commands, so only plain names pass.
"""
from __future__ import annotations

import json
import os
import re
import sys

# What a machine, label or scenario name may be.
WORD = re.compile(r"^[A-Za-z0-9_-]+$")
SYSTEMS = ("linux", "macos", "windows")


def machines(text: str) -> str:
    text = text.strip()
    try:
        listed = json.loads(text) if text else []
    except json.JSONDecodeError as error:
        raise SystemExit(f"ISONOMIC_QA_MACHINES is not JSON: {error}")
    if not isinstance(listed, list):
        raise SystemExit("ISONOMIC_QA_MACHINES is not a list")
    out = []
    for m in listed:
        ok = (
            isinstance(m, dict)
            and isinstance(m.get("name"), str)
            and WORD.match(m["name"])
            and m.get("os") in SYSTEMS
            and isinstance(m.get("labels"), list)
            and m["labels"]
            and all(isinstance(x, str) and WORD.match(x) for x in m["labels"])
        )
        if not ok:
            raise SystemExit("ISONOMIC_QA_MACHINES: an entry needs a name, an os and labels")
        out.append({"name": m["name"], "os": m["os"], "labels": m["labels"]})
    return json.dumps(out)


def scenarios(text: str) -> str:
    names = text.split()
    if not names or names == ["all"]:
        return "all"
    for name in names:
        if not WORD.match(name):
            raise SystemExit(f"not a scenario name: {name!r}")
    return " ".join(names)


def main() -> int:
    args = sys.argv[1:]
    if args[:1] == ["machines"]:
        print(machines(os.environ.get("ISONOMIC_QA_MACHINES", "")))
    elif args[:1] == ["scenarios"]:
        print(scenarios(os.environ.get("ISONOMIC_QA_SCENARIOS", "")))
    else:
        print(__doc__, file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    sys.exit(main())
