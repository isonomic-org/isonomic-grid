#!/usr/bin/env bash
# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later
#
# The looks: frames an end-to-end run marked for a look by eye, each with a
# question (looks.jsonl). When ISONOMIC_QA_REVIEWER names a program, each
# look is given to it: the look's JSON line on standard input, and
# ISONOMIC_QA_LOOK_IMAGE (the frame's full path) and ISONOMIC_QA_LOOK_QUESTION
# in its environment. Its first line of output is its answer: "yes", or "no:"
# and what is wrong. Anything else, or no answer within ten minutes, is
# "unsure".
#
#   look.sh <e2e out dir>     writes <dir>/looks.md
#
# The answers are advice for a person: this step never fails a run, and the
# scenarios' own checks decide pass or fail.
set -uo pipefail
dir=${1:?name the end-to-end output folder}
looks="$dir/looks.jsonl"
md="$dir/looks.md"
if [ ! -s "$looks" ]; then
  echo "no frames were marked for a look (no offscreen renderer here?)"
  exit 0
fi
count=$(wc -l < "$looks" | tr -d ' ')
if [ -z "${ISONOMIC_QA_REVIEWER:-}" ]; then
  echo "$count frames marked for a look under $dir/looks; no reviewer is set up"
  {
    echo "$count frames marked for a look, under \`looks/\`; no reviewer is set up."
  } > "$md"
  exit 0
fi
limit() { if command -v timeout > /dev/null; then timeout 600 "$@"; else "$@"; fi; }
no=0
{
  echo "| Look | Answer |"
  echo "| --- | --- |"
} > "$md"
while IFS= read -r line; do
  image=$("${ISONOMIC_QA_PYTHON:-python3}" -I -c 'import json,sys; print(json.loads(sys.argv[1])["image"])' "$line")
  question=$("${ISONOMIC_QA_PYTHON:-python3}" -I -c 'import json,sys; print(json.loads(sys.argv[1])["question"])' "$line")
  answer=$(printf '%s\n' "$line" \
    | ISONOMIC_QA_LOOK_IMAGE="$dir/$image" ISONOMIC_QA_LOOK_QUESTION="$question" \
      limit "$ISONOMIC_QA_REVIEWER" 2> /dev/null | head -n 1)
  case "$answer" in
    yes | yes.* | Yes*) answer=yes ;;
    no:* | No:*) no=$((no + 1)) ;;
    *) answer=unsure ;;
  esac
  answer=${answer//|//}
  echo "| $image | $answer |" >> "$md"
done < "$looks"
echo "$count looks, $no answered no; see $md"
exit 0
