#!/usr/bin/env bash
# Copyright 2026 Anud Inc.
# SPDX-License-Identifier: GPL-3.0-or-later
#
# The looks: frames an end-to-end run marked for a look by eye, each with a
# question (looks.jsonl). When ISONOMIC_QA_REVIEWER names a program, each
# look is given to it: the look's JSON line on standard input, and
# ISONOMIC_QA_LOOK_IMAGE (the frame's full path) and ISONOMIC_QA_LOOK_QUESTION
# in its environment. Its first line of output is its answer, in any case:
# "yes" (alone or followed by a space or punctuation), or "no:" and what is
# wrong. Anything else, or no answer within ten minutes
# (ISONOMIC_QA_LOOK_SECONDS), is "unsure". The limit needs no `timeout`
# program, so it holds on macOS too.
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
seconds=${ISONOMIC_QA_LOOK_SECONDS:-600}
# Runs the reviewer, stopping it after $seconds. Stopping the watch also
# stops its sleep, so nothing is left behind.
limit() {
  "$@" <&0 &
  local pid=$!
  (
    nap=
    trap '[ -n "$nap" ] && kill "$nap"; exit 0' TERM
    sleep "$seconds" &
    nap=$!
    wait "$nap"
    kill "$pid"
  ) > /dev/null 2>&1 &
  local watch=$!
  wait "$pid"
  local status=$?
  kill "$watch" 2> /dev/null
  wait "$watch" 2> /dev/null
  return $status
}
said=$(mktemp)
trap 'rm -f "$said"' EXIT
no=0
{
  echo "| Look | Answer |"
  echo "| --- | --- |"
} > "$md"
while IFS= read -r line; do
  image=$("${ISONOMIC_QA_PYTHON:-python3}" -I -c 'import json,sys; print(json.loads(sys.argv[1])["image"])' "$line")
  question=$("${ISONOMIC_QA_PYTHON:-python3}" -I -c 'import json,sys; print(json.loads(sys.argv[1])["question"])' "$line")
  # The answer goes to a file, so a reviewer's leftover children cannot
  # hold the reading open past the limit.
  printf '%s\n' "$line" \
    | ISONOMIC_QA_LOOK_IMAGE="$dir/$image" ISONOMIC_QA_LOOK_QUESTION="$question" \
      limit "$ISONOMIC_QA_REVIEWER" > "$said" 2> /dev/null
  answer=$(head -n 1 "$said" | tr -d '\r')
  lower=$(printf '%s' "$answer" | tr '[:upper:]' '[:lower:]')
  case "$lower" in
    yes | yes[[:space:][:punct:]]*) answer=yes ;;
    no:*) no=$((no + 1)) ;;
    *) answer=unsure ;;
  esac
  answer=${answer//|//}
  echo "| $image | $answer |" >> "$md"
done < "$looks"
echo "$count looks, $no answered no; see $md"
exit 0
