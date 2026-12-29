# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later

"""Produce CSV outputs in memory. The shared recorder handles files."""

import _csv
import csv
import hashlib
import io
import json
import sys
from pathlib import Path


def digest(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


pins = {
    "python": "3.12.3",
    "python_sha256": "fe64b1ed12bf1c6b3fee2aa6ad1d77e57515b9771cdbc98cd97bf59272870dff",
    "csv_sha256": "46004923196e98a67f87d30da64d070027c81f144f5ac91242fbfae33507dda8",
    "csv_license": "PSF-2.0",
}
if (sys.version.split()[0] != pins["python"] or _csv.__spec__.origin != "built-in"
        or digest(sys.executable) != pins["python_sha256"]
        or digest(csv.__file__) != pins["csv_sha256"]):
    raise SystemExit("CSV runtime does not match the pinned build")

cases = []
for name, delimiter, rows in [
    ("commas", ",", [["a,b", "c"], ["d", "e,f"]]),
    ("tabs", "\t", [["a\tb", "☕"], ["c", "d"]]),
    ("quotes", ",", [['"a"', 'b"c', '"']]),
    ("newline", ";", [["a\nb", "c;d"]]),
    ("crlf", ",", [["a\r\nb", "c"]]),
    ("empty", ",", [[""], ["a"], [""]]),
    ("last", ",", [["a", ""], ["", "b"]]),
    ("unicode", "|", [["😀", "e\u0301", "א"]]),
    ("spaces", ",", [[" a", "b "]]),
    ("mark", ",", [["\ufeffa", "b"]]),
]:
    stream = io.StringIO(newline="")
    csv.writer(stream, delimiter=delimiter, lineterminator="\n").writerows(rows)
    text = stream.getvalue()
    tags = ["regression:38"] if name == "mark" else ["trap:whitespace"]
    cases.append(dict(id=name + "-write", fn="write", input=[delimiter, rows], ok=text, tags=tags))
    # Quote the leading mark to distinguish content from a file signature.
    source = '"\ufeffa",b\n' if name == "mark" else text
    parsed = list(csv.reader(io.StringIO(source, newline=""), delimiter=delimiter))
    cases.append(dict(id=name + "-read", fn="read", input=[delimiter, source], ok=parsed, tags=tags))

print(json.dumps(dict(pins=pins, cases=cases)))
