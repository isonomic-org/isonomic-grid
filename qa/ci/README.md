# Grid QA in CI

`.github/workflows/grid-qa.yml` runs the workspace's tests and the grid's
end-to-end run: nightly for every scenario, and by hand for the scenarios you
name.

| File | What it does |
| --- | --- |
| `plan.sh` | The workflow's plan: the scenarios and the machines. |
| `plan.py` | Reads the list of machines and the scenario names; plain names only. |
| `test_plan.py` | Tests of the plan, `plan.sh` and `look.sh`; the Plan job runs them first. |
| `run.sh` | One machine's run: `cargo test`, the end-to-end run, the looks. Writes `status.md`. |
| `look.sh` | Gives the frames marked for a look to a reviewer, when one is set up. |
| `../../crates/grid-gpui/examples/e2e/` | The end-to-end run itself. |

## The end-to-end run

```sh
cargo run -p grid-gpui --example e2e -- --list            # the scenarios
cargo run -p grid-gpui --example e2e -- --out runs/grid/local sort edit
cargo run -p grid-gpui --example e2e -- --videos menu    # a video even when it passes
cargo run -p grid-gpui --example e2e -- --no-frames      # as a machine without the renderer
qa/ci/run.sh                                              # what a machine runs
```

Each scenario opens a new offscreen window, on the demo's orders or on the
playground's 100,000 rows, and drives it the way a person does: keys, typed text, clicks, double clicks,
drags and the wheel all go through the window's own input dispatch. Its checks
read the grid's state after each step. The clock is the test clock and the
rows come from a fixed seed, so a run decides the same way every time.

| Scenario | Covers |
| --- | --- |
| `demo` | the demo's steps by hand, in its window: load (amounts with their written places), sort, filter, select, edit, undo, the changes to save |
| `load` | titles, first and last rows, row count, cells drawn for one screen only |
| `scroll` | wheel, Command with End and Home, a wheel past the end, virtualization |
| `sort` | title clicks through ascending, descending and none; ties by row; empty values last both ways |
| `search` | the search bar, ignoring case and accents; the cells start below it and the first row's last cell shows |
| `filter` | the column menu opened and closed by keys; column conditions; clearing |
| `find` | the find bar, Enter and F3 |
| `group` | grouping by a column, opening and closing a group by click |
| `select` | click, Shift and Command clicks, select all, row and column |
| `range-drag` | a range dragged with the pointer, and held below the cells to scroll |
| `keyboard` | arrows, Tab wrapping, Home, End, Page Up and Down, Command with arrows |
| `edit` | typing, Enter, F2, Escape, a refused value, double click, Space on yes-or-no |
| `undo` | undo and redo of edits, added and deleted rows, fill down |
| `clipboard` | copy, paste, cut, a refused paste, Delete |
| `resize` | dragging a column's edge, double click to fit, the least width |
| `reorder` | dragging a title onto another; a click still sorts |
| `pinning` | pinned columns and rows stay while the rest scrolls, pixel for pixel |
| `hide` | hiding and showing columns |
| `menu` | the context menu on a title and on a cell, and its actions |
| `stable` | the selection and undo follow their row through sorts and filters |
| `edges` | a paste on the last row, typing on a group row, clearing every cell |

Not driven by the pointer yet: the filter menu's checklist and the filter
builder's parts. Their positions are only reachable from the test context
of `cargo test` (`tests/filter_menus.rs` and `tests/builder.rs` press them).

## What a run leaves

`runs/grid/<UTC date>-<system>-<arch>/` by default (ignored by git):

| Path | What |
| --- | --- |
| `status.md` | the steps, then one row per scenario |
| `tests.log`, `e2e.log`, `looks.log` | each step's output |
| `e2e/results.json` | every scenario: result, message, time, steps, video, looks |
| `e2e/failures/<scenario>.mp4` | a failed scenario's frames, two a second, one per step |
| `e2e/videos/<scenario>.mp4` | with `--videos`, the same for a scenario that passed |
| `e2e/looks/`, `e2e/looks.jsonl` | frames marked for a look by eye, each with its question |
| `e2e/looks.md` | the reviewer's answers, when one is set up |

The video needs the offscreen renderer (macOS; Linux with a Vulkan driver,
such as a software one) and `ffmpeg`. Without `ffmpeg` the frames are
kept as PNG files instead. Windows has no offscreen renderer: the scenarios
run and decide the same way, without frames.

## Looks and the reviewer

Some things only an eye can judge: that a menu fits the window, that a
pinned column reads well. A scenario marks such a frame with a question;
the checks never depend on it. When `ISONOMIC_QA_REVIEWER` names a program,
`look.sh` gives it each look (see the script for what it receives) and
writes its answers to `looks.md`. An answer is "yes" or "no:" and the
reason, in any case; anything else, or none within ten minutes
(`ISONOMIC_QA_LOOK_SECONDS`), is "unsure". A "no" is advice for a person to look
into, not a failed run.

## What runs when

| Event | Scenarios |
| --- | --- |
| Nightly, 03:00 UTC | every one |
| By hand, `all` (the default) | every one |
| By hand, names | those |

The workflow does not start on pull requests. To test a branch before it
merges, run the workflow by hand on that branch.

## Where it runs

The repository variable `ISONOMIC_QA_MACHINES` lists the machines, as JSON:

```json
[{"name": "example", "os": "linux", "labels": ["self-hosted", "example"]}]
```

`os` is `linux`, `macos` or `windows`; `labels` are the labels a job asks
for. Every run uses every machine listed. GitHub's Windows machine runs
every time; its Linux machine runs when no Linux machine is listed, or by
hand with "hosted". GitHub's macOS machine runs only by hand with "macos"
ticked, never nightly. GitHub's machines run this repository's steps only,
with no extra steps and no keys. With the variable unset, the run uses
GitHub's Linux and Windows machines.

The machines must be registered for this repository (or for a group of
runners it may use).

## Extra steps

A listed machine's job and the report can run steps kept outside this repository (GitHub's machines never do)
(`.github/actions/extra-steps`): one before the run and one after it, given
the run's output folder and name. A step before the run may set up the
reviewer by writing `ISONOMIC_QA_REVIEWER` to `$GITHUB_ENV`. They run only
when the repository variables `ISONOMIC_QA_EXTRA_REPO` and
`ISONOMIC_QA_EXTRA_REF` and the secret `ISONOMIC_QA_EXTRA_KEY` are set, and
they never fail a run. `ISONOMIC_QA_EXTRA_REF` names the commit (best, a
full commit ID, which is checked) or tag they run at: they are fetched at
that ref only, so a later push to that repository changes nothing here
until the variable is changed.
