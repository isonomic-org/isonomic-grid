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
    "python_sha256": "77832184a9edb53ff4ad1610b22239791a593307586fce3594daaf748f74ad66",
    "csv_sha256": "5d74267a2b0d07c1eb468634047edfc915b101412f93f3e51419d97b879f8dcf",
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

# Project each imported record into an integer and two optional text cells.
for name, delimiter, text in [
    ("commas", ",", 'id,name,note\n1,"a,b","line\nbreak"\n2,c,"say ""hi"""\n'),
    ("short", ",", "id,name,note\r\n3,Jo\r\n4,,last\r\n5\r\n"),
    ("tabs", "\t", 'id\tname\tnote\n-7\t"two\twords"\t😀\n8\tא\t\n'),
    ("integer", ";", "id;name;note\n9007199254740993;large;exact\n"),
]:
    reader = csv.DictReader(io.StringIO(text, newline=""), delimiter=delimiter)
    titles = reader.fieldnames
    records = [[int(row["id"]), row["name"] or None, row["note"] or None] for row in reader]
    cases.append(dict(id=name + "-import", fn="import_rows", input=[delimiter, text],
                      ok=[titles, records], tags=["trap:integer", "trap:order"]))

print(json.dumps(dict(pins=pins, cases=cases)))
