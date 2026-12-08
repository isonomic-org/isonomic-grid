#!/usr/bin/env python3
# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests of plan.py: python3 -I qa/ci/test_plan.py"""
import json
import sys
import unittest
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import plan  # noqa: E402


class Machines(unittest.TestCase):
    def test_empty_is_none(self):
        self.assertEqual(plan.machines(""), "[]")
        self.assertEqual(plan.machines("  "), "[]")

    def test_entries_are_kept(self):
        text = '[{"name": "mac-a", "os": "macos", "labels": ["self-hosted", "mac-a"], "x": 1}]'
        got = json.loads(plan.machines(text))
        self.assertEqual(got, [{"name": "mac-a", "os": "macos", "labels": ["self-hosted", "mac-a"]}])

    def test_refused(self):
        for text in [
            "{}",
            "not json",
            '[{"name": "a b", "os": "linux", "labels": ["x"]}]',
            '[{"name": "a", "os": "beos", "labels": ["x"]}]',
            '[{"name": "a", "os": "linux", "labels": []}]',
            '[{"name": "a", "os": "linux", "labels": ["$(x)"]}]',
        ]:
            with self.assertRaises(SystemExit, msg=text):
                plan.machines(text)


class Scenarios(unittest.TestCase):
    def test_all(self):
        self.assertEqual(plan.scenarios(""), "all")
        self.assertEqual(plan.scenarios("all"), "all")

    def test_names(self):
        self.assertEqual(plan.scenarios(" sort  range-drag "), "sort range-drag")

    def test_refused(self):
        for text in ["sort;rm", "a$b", "`x`"]:
            with self.assertRaises(SystemExit, msg=text):
                plan.scenarios(text)


if __name__ == "__main__":
    unittest.main()
