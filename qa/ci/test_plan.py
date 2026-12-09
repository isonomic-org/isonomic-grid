#!/usr/bin/env python3
# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later
"""Tests of plan.py, plan.sh and look.sh: python3 -I qa/ci/test_plan.py"""
import json
import os
import re
import shutil
import subprocess
import sys
import tempfile
import time
import unittest
from pathlib import Path

HERE = Path(__file__).resolve().parent
BASH = shutil.which("bash")

sys.path.insert(0, str(HERE))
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


def bash(script, *args, env=None):
    full = {k: v for k, v in os.environ.items() if not k.startswith("ISONOMIC_QA_")}
    full["ISONOMIC_QA_PYTHON"] = sys.executable
    full.update(env or {})
    return subprocess.run(
        [BASH, str(HERE / script), *args], env=full, capture_output=True, text=True, check=True
    )


LINUX = '[{"name": "lin-a", "os": "linux", "labels": ["self-hosted", "lin-a"]}]'
BOTH = (
    '[{"name": "lin-a", "os": "linux", "labels": ["lin-a"]},'
    ' {"name": "win-a", "os": "windows", "labels": ["win-a"]}]'
)


@unittest.skipIf(BASH is None, "no bash here")
class Hosted(unittest.TestCase):
    def plan(self, **env):
        lines = bash("plan.sh", env=env).stdout.splitlines()
        return dict(line.split("=", 1) for line in lines)

    def test_no_machines_means_both_of_githubs(self):
        got = self.plan(ISONOMIC_QA_EVENT="schedule")
        self.assertEqual(json.loads(got["hosted"]), ["ubuntu-latest", "windows-latest"])
        self.assertEqual(got["machines"], "[]")
        self.assertEqual(got["scenarios"], "all")

    def test_a_listed_linux_needs_no_stand_in_and_windows_always_runs(self):
        got = self.plan(ISONOMIC_QA_EVENT="schedule", ISONOMIC_QA_MACHINES=LINUX)
        self.assertEqual(json.loads(got["hosted"]), ["windows-latest"])
        got = self.plan(ISONOMIC_QA_EVENT="schedule", ISONOMIC_QA_MACHINES=BOTH)
        self.assertEqual(json.loads(got["hosted"]), ["windows-latest"])

    def test_macos_only_by_hand_and_when_ticked(self):
        got = self.plan(ISONOMIC_QA_EVENT="workflow_dispatch")
        self.assertNotIn("macos-latest", json.loads(got["hosted"]))
        got = self.plan(ISONOMIC_QA_EVENT="workflow_dispatch", ISONOMIC_QA_MACOS="true")
        self.assertEqual(json.loads(got["hosted"])[-1], "macos-latest")
        got = self.plan(ISONOMIC_QA_EVENT="schedule", ISONOMIC_QA_MACOS="true")
        self.assertNotIn("macos-latest", json.loads(got["hosted"]))
        got = self.plan(
            ISONOMIC_QA_EVENT="workflow_dispatch",
            ISONOMIC_QA_HOSTED="true",
            ISONOMIC_QA_MACOS="true",
            ISONOMIC_QA_MACHINES=BOTH,
        )
        self.assertEqual(
            json.loads(got["hosted"]), ["ubuntu-latest", "windows-latest", "macos-latest"]
        )

    def test_by_hand_hosted_adds_linux(self):
        got = self.plan(
            ISONOMIC_QA_EVENT="workflow_dispatch",
            ISONOMIC_QA_HOSTED="true",
            ISONOMIC_QA_MACHINES=BOTH,
            ISONOMIC_QA_SCENARIOS="sort edit",
        )
        self.assertEqual(json.loads(got["hosted"]), ["ubuntu-latest", "windows-latest"])
        self.assertEqual(got["scenarios"], "sort edit")

    def test_scenarios_only_by_hand(self):
        got = self.plan(ISONOMIC_QA_EVENT="schedule", ISONOMIC_QA_SCENARIOS="sort")
        self.assertEqual(got["scenarios"], "all")


@unittest.skipIf(BASH is None, "no bash here")
class Looks(unittest.TestCase):
    def setUp(self):
        self.dir = Path(tempfile.mkdtemp())
        self.addCleanup(shutil.rmtree, self.dir)

    def look(self, answers):
        """Runs look.sh with a reviewer that gives these first lines, in order."""
        lines = [json.dumps({"image": f"looks/a-{i:02}.png", "question": "fine?"}) for i in range(len(answers))]
        (self.dir / "looks.jsonl").write_text("".join(line + "\n" for line in lines))
        (self.dir / "answers").write_text("".join(a + "\n" for a in answers))
        reviewer = self.dir / "reviewer.sh"
        reviewer.write_text(
            "#!/usr/bin/env bash\n"
            'n=$(basename "$ISONOMIC_QA_LOOK_IMAGE" .png); n=${n#a-}; n=$((10#$n + 1))\n'
            'sed -n "${n}p" "$(dirname "$0")/answers"\n'
            'echo "a second line that is never read"\n'
        )
        reviewer.chmod(0o755)
        out = bash("look.sh", str(self.dir), env={"ISONOMIC_QA_REVIEWER": str(reviewer)})
        rows = (self.dir / "looks.md").read_text().splitlines()[2:]
        return [row.split(" | ")[1].rstrip(" |") for row in rows], out.stdout

    def test_answers(self):
        got, said = self.look(["yes", "Yes, it is", "no: the menu runs off | the edge", "maybe", ""])
        self.assertEqual(got, ["yes", "yes", "no: the menu runs off / the edge", "unsure", "unsure"])
        self.assertIn("5 looks, 1 answered no", said)

    def test_answers_ignore_case_but_not_longer_words(self):
        got, said = self.look(["YES", "yes!", "Yes.", "Yesterday it was", "yess", "NO: cut off", "no", "nope: x"])
        self.assertEqual(got, ["yes", "yes", "yes", "unsure", "unsure", "NO: cut off", "unsure", "unsure"])
        self.assertIn("8 looks, 1 answered no", said)

    def test_a_reviewer_that_hangs_is_stopped(self):
        (self.dir / "looks.jsonl").write_text('{"image": "looks/a-00.png", "question": "q"}\n')
        reviewer = self.dir / "reviewer.sh"
        # The child keeps the output open after the reviewer is stopped.
        reviewer.write_text("#!/usr/bin/env bash\nsleep 30 &\nsleep 30\necho yes\n")
        reviewer.chmod(0o755)
        started = time.monotonic()
        out = bash("look.sh", str(self.dir), env={"ISONOMIC_QA_REVIEWER": str(reviewer), "ISONOMIC_QA_LOOK_SECONDS": "0"})
        self.assertLess(time.monotonic() - started, 15)
        self.assertIn("| looks/a-00.png | unsure |", (self.dir / "looks.md").read_text())
        self.assertIn("1 looks, 0 answered no", out.stdout)

    def test_no_reviewer_never_fails(self):
        (self.dir / "looks.jsonl").write_text('{"image": "looks/a-00.png", "question": "q"}\n')
        out = bash("look.sh", str(self.dir))
        self.assertIn("no reviewer is set up", out.stdout)
        self.assertIn("1 frames marked", (self.dir / "looks.md").read_text())

    def test_nothing_marked(self):
        out = bash("look.sh", str(self.dir))
        self.assertIn("no frames were marked", out.stdout)


class OldBash(unittest.TestCase):
    """macOS ships bash 3.2, where an empty array's "${a[@]}" under set -u
    stops the script, so each expansion must be guarded: ${a[@]+"${a[@]}"}."""

    def test_every_array_expansion_is_guarded(self):
        bare = re.compile(r'(?<!\+)"\$\{(\w+)\[@\]\}"')
        for script in sorted(HERE.glob("*.sh")):
            for number, line in enumerate(script.read_text().splitlines(), 1):
                for match in bare.finditer(line):
                    guard = "${%s[@]+" % match.group(1)
                    self.assertIn(guard, line[: match.start()], f"{script.name}:{number}")


if __name__ == "__main__":
    unittest.main()
