# Performance baseline for 1.0

Scroll, sort and edit at 100,000 and 1,000,000 rows, each given as a time and as a ratio to a reference measured in the same run on the same machine. A time holds only for the machine it was taken on; a ratio holds much better across machines, so a later run anywhere is compared with this one by its ratios.

## How to run it

```sh
cargo xtask perf                      # 100,000 and 1,000,000 rows, 5 runs
cargo xtask perf 250000 --runs 9 --frames 400
cargo run --release -p grid-gpui --example frames 1000000 300
```

`cargo xtask perf` runs `crates/grid-formats/examples/perf` in a release build and prints the table below. It only reports: no time can make it fail. `frames` times the view's own share of a frame in an offscreen window (see [Scrolling in the view](#scrolling-in-the-view)).

## The reference

**R** is the time to sum an integer column of 1,000,000 seeded rows, every row read as a cell is read (`Table::get`, then a match on the value). It is measured fifteen times before the work and fifteen times after it; the median before is R, and the one after shows how far the machine drifted meanwhile. Every ratio below is a time divided by R. `frames` measures the same R in its own run.

## What is measured

The timed table has 30 columns: an integer ID, a float amount, a name of about 906,000 distinct words at 1,000,000 rows, then integers, floats, eight-word text, dates and yes-or-no values repeating. Everything is seeded, so every run reads the same numbers. Each figure is the median of 5 runs.

- **Scroll: one frame's visible cells.** For 200 viewports at seeded scroll offsets over the whole table (both axes, the ID column pinned), the layout's visible rows and columns, each cell's rectangle, its value read through the view row of a sorted view, and its text in the column's format. 1,920 by 2,910 view units: 120 or 121 rows of 20 to 22 columns, 2,400 to 2,662 cells. A run's figure is its mean frame; the 99th percentile is over every frame of every run.
- **Sort by an integer column**, and **by a text column**: first (a new word was just added, so the column's words are ranked again) and later (the ranks are known).
- **Edit one cell, view again.** One cell of the ID column set through `MemorySource::apply`, then the view worked out again under a filter (amounts under 500, about half the rows) and a sort by the ID.
- **Paste 100 by 10 cells** copied as text from the top of the view, and **fill 1,000 cells down** one column, each through `Pasted::edits` and one `apply`, the view worked out again; then **undo** of each, its inverse edits through the same source, the view worked out again.

## Results

An 8-core arm64 Linux virtual machine, release build, 9 December 2026, R = 5.56 ms (5.57 after). Three runs agree to within 10% on every ratio; the middle one:

| Measure | Rows | Median ms | Ratio to R | Budget (B16) |
|---|---|---|---|---|
| Scroll: one frame's visible cells | 100,000 | 0.59 | 0.11 | under 6 ms a frame |
| Scroll: 99th percentile frame | 100,000 | 0.67 | 0.12 | under 6 ms a frame |
| Sort by an integer column | 100,000 | 2.53 | 0.45 | under 150 ms |
| Sort by a text column, first | 100,000 | 31.4 | 5.64 | under 1.5 s |
| Sort by a text column, later | 100,000 | 2.64 | 0.47 | under 150 ms |
| Edit one cell, view again | 100,000 | 2.12 | 0.38 | none |
| Paste 100 by 10 cells, view again | 100,000 | 2.56 | 0.46 | none |
| Undo the paste, view again | 100,000 | 2.49 | 0.45 | none |
| Fill 1,000 cells down, view again | 100,000 | 2.51 | 0.45 | none |
| Undo the fill, view again | 100,000 | 2.43 | 0.44 | none |
| Scroll: one frame's visible cells | 1,000,000 | 0.72 | 0.13 | under 6 ms a frame |
| Scroll: 99th percentile frame | 1,000,000 | 0.80 | 0.14 | under 6 ms a frame |
| Sort by an integer column | 1,000,000 | 69.0 | 12.4 | under 150 ms |
| Sort by a text column, first | 1,000,000 | 536 | 96.4 | under 1.5 s |
| Sort by a text column, later | 1,000,000 | 74.6 | 13.4 | under 150 ms |
| Edit one cell, view again | 1,000,000 | 43.3 | 7.79 | none |
| Paste 100 by 10 cells, view again | 1,000,000 | 44.0 | 7.91 | none |
| Undo the paste, view again | 1,000,000 | 43.6 | 7.83 | none |
| Fill 1,000 cells down, view again | 1,000,000 | 44.1 | 7.92 | none |
| Undo the fill, view again | 1,000,000 | 43.6 | 7.84 | none |

The other two runs, at 1,000,000 rows: integer sort 69.3 and 75.1 ms (12.4 and 13.5 R), first text sort 533 and 548 ms (95.4 and 98.4 R), edit 41.1 and 40.1 ms (7.36 and 7.20 R).

## Scrolling in the view

`frames` draws a grid of 64 narrow columns, 2,880 cells, in an offscreen window: reading the cells, shaping their text (through the line cache), laying them out and painting them into a scene; the renderer's own time is not in it. Mean of 290 frames, three runs each, same machine:

| Pass | Rows | Mean ms | 99th ms | Ratio to R |
|---|---|---|---|---|
| Three rows a frame | 100,000 | 3.93 to 4.06 | 8.05 to 8.46 | 0.73 to 0.74 |
| A screen a frame | 100,000 | 4.91 to 5.31 | 9.01 to 11.2 | 0.89 to 0.99 |
| A screen a frame, back and forth | 100,000 | 3.21 to 3.23 | 3.53 to 3.59 | 0.58 to 0.60 |
| Three rows a frame | 1,000,000 | 3.97 to 4.44 | 8.23 to 8.84 | 0.74 to 0.82 |
| A screen a frame | 1,000,000 | 5.03 to 5.31 | 9.32 to 10.1 | 0.93 to 0.98 |
| A screen a frame, back and forth | 1,000,000 | 3.18 to 3.38 | 3.29 to 3.94 | 0.59 to 0.63 |

## Where each budget stands

The budgets in `docs/spec/view.md` (B16) are set for an Intel Mac. On this machine:

- **Frame while scrolling, about 2,500 cells, under 6 ms with 60 fps held: the mean is met here and thin on the budget's machine; the 99th percentile is not met when new text comes in.** Reading and formatting the visible cells is 0.6 to 0.7 ms, an eighth of the frame; the row count barely moves it (0.59 ms at 100,000 rows, 0.72 at 1,000,000, the cells being further apart in memory). The view's whole share is 4 to 5 ms here at 2,880 cells; the Intel Mac measured 5.4 to 5.8 ms scrolling and 7.0 to 7.2 ms for a screen a frame (`docs/status-2026-11-29.md`), so a screen a frame is over there. The 99th percentile is 8 to 11 ms here in both passes that bring in new text (three rows a frame, a screen a frame), so frames are dropped now and then; it is under 4 ms back and forth, all from the cache. The renderer's time and the semantic shadow are not in these figures.
- **Sort by one numeric key, under 150 ms: met,** 69 to 75 ms at 1,000,000 rows.
- **First sort of a text column, under 1.5 s: met,** 533 to 548 ms at 1,000,000 rows with about 906,000 distinct words, more than the budget's 250,000.
- **Later sorts of the same text column, under 150 ms: met,** 74 to 76 ms.
- **Edits.** B16 sets no budget for an edit. A cell edit or a 1,000-cell paste or fill, and the undo of either, costs one run of the view's query: 2 to 3 ms at 100,000 rows, 40 to 44 ms at 1,000,000 under a filter and a sort. The edit itself is a small part: the paste and fill cost under 1 ms more than one cell. Sizes under 10,000 rows are refused, so a paste or fill always writes cells and never adds rows. From 100,000 rows the grid works the query out off the window's thread (`docs/spec/background.md`), so this is how long the old rows stay shown, not a frame held up.
- **Not covered here:** opening 1,000,000 rows to a first frame, 10,000 live updates a second, a windowed source of 100,000,000 rows, memory. The filters, grouping, pivot and height index of B16 are timed by `cargo run --release -p grid-query --example bench`.

## Checks in CI

CI checks counters, never times. The example's tests (`cargo test -p grid-formats --example perf`) check that a frame reads the same cells at 2,000 and 20,000 rows over the same offsets, that the top of the view reads every visible cell once, that a paste and a fill write 1,000 cells and their undo puts every value back, that an edit is in the view worked out again, and that a new word makes the next text sort rank the words again.
