# Performance baseline for 1.0

Scroll, sort and edit at 100,000 and 1,000,000 rows, each given as a time and as a ratio to a reference measured in the same run on the same machine. A time holds only for the machine it was taken on; a ratio is meant to carry across machines better, though it has so far been taken on one machine only; a later run is compared with this one by its ratios, and by times only on the same machine. The reference runs none of the grid's code, so a change to the grid moves the ratios of what it changes and nothing else.

## How to run it

```sh
cargo xtask perf                      # 100,000 and 1,000,000 rows, 5 runs
cargo xtask perf 250000 --runs 9 --frames 400
cargo run --release -p grid-gpui --example frames 1000000 300
```

`cargo xtask perf` runs `crates/grid-formats/examples/perf` in a release build and prints the table below. It only reports: no time can make it fail. Sizes run from 10,000 to 10,000,000 rows, runs from 1 to 1,000 and frames from 1 to 100,000; anything else is refused with the usage. `frames` times the view's own share of a frame in an offscreen window (see [Scrolling in the view](#scrolling-in-the-view)).

## The reference

**R** is the time to sum 1,000,000 seeded integers held in a plain vector, one at a time (each read through `black_box`, so the loop is not vectorized away). It is measured fifteen times before the work and fifteen times after it; the median before is R, and the one after shows how far the machine drifted meanwhile. Every ratio below is a time divided by R. `frames` measures the same R in its own run.

## What is measured

The timed table has 30 columns: an integer key (values below 1,000,000, with ties), a float amount, a name of about 906,000 distinct words at 1,000,000 rows, then, repeating, a date, a yes-or-no value, an integer, a float and eight-word text. Everything is seeded, so every run reads the same numbers. Each figure is the median of 5 runs.

- **Scroll: one frame's visible cells.** For 200 viewports at seeded scroll offsets over the whole table (both axes, the key column pinned), the layout's visible rows and columns, each cell's rectangle, its value read through the view row of a sorted view, and its text in the column's format. 1,920 by 2,910 view units: 120 or 121 rows of 20 to 22 columns, 2,400 to 2,662 cells. One untimed pass comes first; a run's figure is its mean frame, and the 99th percentile (nearest rank) is over every frame of every run.
- **Sort by an integer column** (the key), and **by a text column** (the name): first (a new word was just added, so the column's words are ranked again) and later (the ranks are known).
- **Edit one cell, view again.** One cell of the key column set through `MemorySource::apply`, then the view worked out again under a filter (amounts under 500, about half the rows) and a sort by the key.
- **Paste 100 by 10 cells** copied as text from the top of the view, and **fill 1,000 cells down** one column, each through `Pasted::edits` and one `apply`, the view worked out again; then **undo** of each, its inverse edits through the same source, the view worked out again. Sizes under 10,000 rows are refused, so a paste or fill always writes cells and never adds rows.

## Results

An 8-core arm64 Linux machine, release build, 9 December 2026, R = 0.555 ms (0.548 after). Three runs agree to within 6% on every ratio (within 3% but for the 100,000-row frame); the third:

| Measure | Rows | ms | Ratio to R | Budget (B16) |
|---|---|---|---|---|
| Scroll: one frame's visible cells, median | 100,000 | 0.588 | 1.06 | under 6 ms a frame (cells only) |
| Scroll: 99th percentile frame | 100,000 | 0.664 | 1.20 | under 6 ms a frame (cells only) |
| Sort by an integer column | 100,000 | 2.52 | 4.54 | under 150 ms |
| Sort by a text column, first | 100,000 | 31.3 | 56.4 | under 1.5 s |
| Sort by a text column, later | 100,000 | 2.61 | 4.70 | under 150 ms |
| Edit one cell, view again | 100,000 | 2.12 | 3.81 | none |
| Paste 100 by 10 cells, view again | 100,000 | 2.54 | 4.58 | none |
| Undo the paste, view again | 100,000 | 2.42 | 4.36 | none |
| Fill 1,000 cells down, view again | 100,000 | 2.49 | 4.49 | none |
| Undo the fill, view again | 100,000 | 2.34 | 4.22 | none |
| Scroll: one frame's visible cells, median | 1,000,000 | 0.706 | 1.27 | under 6 ms a frame (cells only) |
| Scroll: 99th percentile frame | 1,000,000 | 0.770 | 1.39 | under 6 ms a frame (cells only) |
| Sort by an integer column | 1,000,000 | 65.6 | 118 | under 150 ms |
| Sort by a text column, first | 1,000,000 | 499 | 899 | under 1.5 s |
| Sort by a text column, later | 1,000,000 | 70.3 | 127 | under 150 ms |
| Edit one cell, view again | 1,000,000 | 39.6 | 71.4 | none |
| Paste 100 by 10 cells, view again | 1,000,000 | 40.3 | 72.5 | none |
| Undo the paste, view again | 1,000,000 | 40.1 | 72.2 | none |
| Fill 1,000 cells down, view again | 1,000,000 | 40.4 | 72.8 | none |
| Undo the fill, view again | 1,000,000 | 40.2 | 72.5 | none |

The other two runs, at 1,000,000 rows: integer sort 65.3 and 65.6 ms (118 and 116 R), first text sort 489 and 499 ms (884 and 884 R), edit 39.8 and 39.6 ms (71.9 and 70.2 R).

## Scrolling in the view

`frames` draws a grid of 64 narrow columns, 2,880 cells, in an offscreen window: reading the cells, shaping their text (through the line cache), laying them out and painting them into a scene; the renderer's own time is not in it. Mean of 290 frames after 10 untimed ones, three runs each, same machine:

| Pass | Rows | Mean ms | 99th ms | Ratio of the mean to R |
|---|---|---|---|---|
| Three rows a frame | 100,000 | 4.02 to 4.05 | 8.36 to 8.58 | 7.10 to 7.36 |
| A screen a frame | 100,000 | 5.09 to 5.10 | 9.29 to 9.43 | 9.00 to 9.26 |
| A screen a frame, back and forth | 100,000 | 3.31 to 3.36 | 3.62 to 3.79 | 5.83 to 6.08 |
| Three rows a frame | 1,000,000 | 4.00 to 4.25 | 8.29 to 8.90 | 7.11 to 7.19 |
| A screen a frame | 1,000,000 | 5.07 to 5.36 | 9.22 to 10.3 | 8.63 to 9.21 |
| A screen a frame, back and forth | 1,000,000 | 3.28 to 3.37 | 3.57 to 3.98 | 5.70 to 5.82 |

At 1,000,000 rows the ratios spread less than the times: the slower runs had a slower R too (0.563 to 0.591 ms).

## Where each budget stands

The budgets in `docs/spec/view.md` (B16) are set for an Intel Mac. On this machine:

- **Frame while scrolling, about 2,500 cells, under 6 ms with 60 fps held: the mean is met here and thin on the budget's machine; the 99th percentile is not met when new text comes in.** Reading and formatting the visible cells is 0.6 to 0.7 ms, about a sixth of the frame; the row count barely moves it (0.59 ms at 100,000 rows, 0.71 at 1,000,000, the cells being further apart in memory). The view's whole share is 4.0 to 5.4 ms mean here at 2,880 cells; the Intel Mac measured 5.4 to 5.8 ms scrolling and 7.0 to 7.2 ms for a screen a frame (`docs/status-2026-11-29.md`), so a screen a frame is over there. The 99th percentile is 8.3 to 10.3 ms here in both passes that bring in new text (three rows a frame, a screen a frame), so frames are dropped now and then; it is under 4 ms back and forth, all from the cache. The renderer's time and the semantic shadow are not in these figures.
- **Sort by one numeric key, under 150 ms: met,** 65 to 66 ms at 1,000,000 rows.
- **First sort of a text column, under 1.5 s: met,** 489 to 499 ms at 1,000,000 rows with about 906,000 distinct words, more than the budget's 250,000.
- **Later sorts of the same text column, under 150 ms: met,** 70 ms.
- **Edits.** B16 sets no budget for an edit. A cell edit or a 1,000-cell paste or fill, and the undo of either, costs one run of the view's query: 2 to 3 ms at 100,000 rows, 40 to 41 ms at 1,000,000 under a filter and a sort. The edit itself is a small part: the paste and fill cost under 1 ms more than one cell. From 100,000 rows the grid works the query out off the window's thread (`docs/spec/background.md`), so this is how long the old rows stay shown, not a frame held up.
- **Not covered here:** opening 1,000,000 rows to a first frame, 10,000 live updates a second, a windowed source of 100,000,000 rows, memory. Sorting by two keys, the filters, grouping, pivot and height index of B16 are timed by `cargo run --release -p grid-query --example bench`.

## Checks in CI

CI checks counters, never times. The example's tests (`cargo test -p grid-formats --example perf`) check that a frame reads the same cells at 2,000 and 20,000 rows over the same offsets; that the top of the view reads 120 rows of exactly the 20 columns that fill it, and the text of each; that a paste and a fill write 1,000 cells, none of them new rows, that the view is worked out after each and after its undo, and that undo puts every value back; that an edit moves its row in the view it gives back; and that a new word, after a first sort, makes the next text sort rank the words again.
