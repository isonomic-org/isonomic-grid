# Status

Newest first.

## 2026-12-06: wording in the specification

- The integration section says where a shared-contract change is requested, in the words of the working rules. The budgets are stated for an Intel Mac. The scope names the grid view by what it is. Two phrases in the status page of 25 November are plainer.
- No code changed, and nothing the grid does changed.

## 2026-12-06: more tests for delimited text, import and paste

- A new test file (`crates/grid-formats/tests/delimited_edges.rs`, eight tests) covers what the existing tests did not: every kind of line break, blank lines, quoted empty fields, quotes inside unquoted fields, an open quote, the byte-order mark away from the start, round trips of awkward fields under four delimiters, 50,000 rows and a 2 MiB field; which type inference picks at each boundary; blank and repeated titles, short and long rows, and the row, column and cell-size limits on import; and paste past the last column and last row, onto read-only columns, with no target rows, and with a bad cell anywhere, which fails the whole paste and leaves the table as it was.
- No product code changed, so no pipeline numbers were taken.
- Defects found while writing them, filed and not fixed here: a date-time with a huge UTC offset panics the parser (#36); a row with one empty field is lost on a write and read (#37); a first field starting with U+FEFF loses it on a write and read (#38); date parts accept a sign (#40); a paste past the last row into read-only columns appends empty rows (#43).

## 2026-12-06: more tests for edit batches and undo

- `crates/grid-query/tests/edits.rs`: a batch refused at its last edit, for each kind of refusal, leaves every row's values, the reported changes and a sorted view as they were; the IDs of rows inserted by a refused batch are not handed out again; a batch refused at the row limit puts its deleted rows back; a restored row is checked like an inserted one.
- `crates/grid-interact/tests/edit_log.rs`: the log keeps only its limit of steps (a limit of zero keeps one); a refused or empty batch does not cut redo and a new edit does; a step undoes its edits newest first and redo brings an inserted row back under its ID; a failed undo or redo changes nothing and can be tried again; a fixed-seed history of 600 mixed steps undoes and redoes to the same states.
- Tests only; no product code changed, so no pipeline numbers.
- Found while writing them, filed and not fixed here: a row put back by a refused batch or by undoing a delete lands at the end of the table, which reorders an unsorted view (#51).

## 2026-12-06: tests for the boundaries of typed cell text

- Two new test files in `grid-formats` (`tests/values.rs`, `tests/dates.rs`, 20 tests) cover what the one round-trip test did not: decimals at the ends of their range and scale, whole-number and reference bounds, floats bit for bit, leap days and month lengths, the year bounds, every day of eight centuries there and back, moments before the epoch, fractions of a second, offsets across midnight and the new year, durations, choices by folded label, hex bytes, blank text for every type, the error's text, and junk (fixed and generated from a fixed seed) that must be refused without a panic.
- No product code changes. Defects found while writing them are filed and not covered by a test yet: #36 (huge and malformed offsets), #40 (signs in date parts), #46 (years outside 0000 to 9999 do not read back), #49 (`micros_from_datetime` overflows), #50 (durations clamp and lose precision), #53 (a sign read as a hex digit), #55 (choice labels with a semicolon or outer spaces do not read back) and #59 (decimals with a scale above 28 do not read back).
- Checked on Linux: format, lint, tests, `cargo xtask deps` and `cargo xtask sizes` pass. The pipeline is untouched, so no bench numbers.

## 2026-12-06: tests for filter trees and the row bitmap

- Two new test files in `crates/grid-query/tests` (`filter.rs`, `filter_values.rs`, with shared tables in `support/mod.rs`), 16 tests, no product code changed.
- Covered now: bitmaps of 0, 1, 2, 63, 64, 65, 127, 128, 129 and 200 rows (nothing set past the end, `not`, `and`, `or`, `ones`, `count`); empty `All`, `Any` and `OneOf`; `Not` keeping null rows; De Morgan and distribution over nested trees; `OneOf` against `Any` of equals, with nulls, repeats and values of another type in the list; an unknown column at any depth; a null value under every comparison; empty text against null; folded needles and text order; integers at `i64::MIN` and `i64::MAX`; not-a-number and the infinities in a float column; each stored type against its own values; filters after cells are rewritten and rows removed; a text column holding only nulls; a filter tree through JSON and back.
- Defects these tests found are filed and not fixed here: `!=` against not-a-number on an integer column (45), not-a-number cells that no filter can select (47), values of another non-numeric type matching rows (56), a deeply nested filter overflowing the stack (58), and bitmaps of different lengths combined (60). Decimals and large integers compared through floats (41) and references ordered as signed (44) were filed already and showed up here too.
- Checked on Linux: format, lint, tests, `cargo xtask deps` and `cargo xtask sizes`. The pipeline is untouched, so no bench numbers.

## 2026-12-06: sort keys tested at their edges

- A new test file (`crates/grid-query/tests/sort_keys.rs`, 20 tests) covers what the sort was not yet tested on: integers, dates, date-times and durations at the ends of their range; floats from infinity to infinity, the smallest subnormals, both zeros as one value and every not-a-number as one value; decimals across scales; choices by option order; choice sets, bytes, custom values, booleans and empty text; later keys ordering the nulls of earlier keys in every mix of directions; a repeated key; empty and one-row tables; ties after rows are put back out of ID order; and the same at 5,000 rows, where the radix path runs, checked against an order computed from the cells themselves. No product code changes, so no pipeline numbers were taken.
- Three defects found and filed, not fixed here: decimals are compared as floats, so different values can tie and one amount at two scales can differ (#41); `compare` ties date-times and durations beyond 2^53 and all references, unlike the sort (#42); references of 2^63 and above sort and filter as negative numbers (#44).

## 2026-12-06: tests for the table's rows, IDs, limits and text ranks

- `grid-core` had no tests of its own. Two files now cover the in-memory table directly: `tests/table.rs` (rows pushed, set, removed and restored; IDs never issued twice; positions and IDs kept in step; refused changes leaving the rows, the dictionary and the version alone; the row, column and cell-size limits; every column type refusing every other type's value and returning its own extreme values exactly) and `tests/text.rs` (ranks agreeing with `compare` through edits, removals and restores; strings that fold alike ranking apart; null text against the empty string; the dictionary keeping one entry per string).
- Tests only; no product code changed. Three defects found on the way are filed and not fixed here: #34 (restoring under the largest ID panics), #35 (the ID counter overflows, and in a release build wraps and reuses IDs), #39 (the cell-size limit skips multi-choice values).

## 2026-11-29: cursors, and the hover and press states of headers and group rows

- The library sets no cursor on its own, so the grid now picks one from what is under the pointer or held by it. A column edge shows the resize cursor, as it did. A header shows the pointing hand, because a click sorts. A group row shows the pointing hand, because a press opens it. A cell being edited shows the I-beam. Any other cell shows the arrow, because a press selects it. A held header shows the closed hand once it starts to move.
- The header under the pointer, and a group row under it, are painted with the library's hover wash. A held header is painted with the stronger press wash until it moves. Leaving the grid clears the hover.
- A new test (`tests/cursor.rs`) covers each of these cursors. Both backends, Linux.
- The component library pin moves to the commit that adds the press tint and the cursor check.

- `frames` (release, Linux, default backend, 2944 cells), main then this branch: three rows a frame mean 3.64 / 3.87 ms, 99th 7.44 / 7.77 ms; a screen a frame mean 4.56 / 4.50 ms, 99th 8.47 / 8.21 ms; back and forth mean 2.87 / 3.18 ms, 99th 3.06 / 3.89 ms. The pointer does not move in the bench, so no tint is painted; the differences are run-to-run noise on a shared machine.

**Not checked:** how the tints look on a real display, or timings on the Mac.

## 2026-11-29: licence stated in the README

- The README now states the licence, GPL-3.0-or-later. LICENSE, every Cargo.toml and every source header already said so. No code changes.

## 2026-11-29: the scrollbars take their width from the theme

- `crates/ui` now pins the component library at `9e466808`, its main later on 29 November. The faster backend's packages stay at 0.1.14, as in the library's own lock file.
- The band the scrollbars sit in is as wide as the track the theme gives (`Scrollbar::track_width`, public since that revision) instead of the library's built-in default, so a theme with wider or narrower bars no longer leaves the cells under or short of them.
- G3 is closed and removed from `docs/requests.md`: the layout viewport the grid gives the scrollbars was already documented (`viewport_from_layout`), and the track width is now public.
- The component library also gained underlines and strikes on text ranges at this revision; the grid does not use them yet.
- Checked on Linux (four cores, a virtual machine): format, lint and the 53 tests pass on the default backend and on the faster one, and `cargo xtask deps` and `cargo xtask sizes` pass. With the default theme the track width is the same as before, so nothing drawn moves; no frame timings were taken, as the paint path is unchanged.

**Not checked yet:** this revision on the Intel Mac.

## 2026-11-29: requests checked against the component library

- G2 (measuring text without drawing it) is closed: the window's text system shapes a line from an event handler, which is how a double click on a column's edge already fits the column (`fit_column` in `pointer.rs`). No frame is waited for. The request is removed from `docs/requests.md`.
- G4 is filed as isonomic-org/isonomic-sdk#72.
- G1 and G3 are being worked on in the component library. For G3, the scrollbar's layout viewport is already documented there (`viewport_from_layout`); the themed track width is the part still to make public.

No code changed.

## 2026-11-29: the component library at its current main

- `crates/ui` now pins the component library at `51d6a592`, its main on 29 November, in place of `834fc6a5`. The faster backend's packages stay at 0.1.14, the version the library's own lock file holds at that revision. No code in this repository had to change.
- Checked on Linux (four cores, a virtual machine): format, lint and the 53 tests pass on the default backend and on the faster one, and `cargo xtask deps` and `cargo xtask sizes` pass. The screenshot example's three frames (`docs/images/grid.png`, `grid-grouped.png`, `grid-pinned.png`) are identical to the pixel with the old ones.

**Not checked yet:** this revision on the Intel Mac, and timings at it. Whether the library's newer code closes any of the requests in `docs/requests.md` is being checked one request at a time.

## 2026-11-26: measured on the Intel Mac; scrolling is inside the frame budget

macOS 15.7 on a 2.6 GHz six-core Intel laptop, release build.

- All 53 tests pass there, on the default backend and on the faster one.
- `frames`, 2,496 cells a frame, the grid's share before the renderer. Three runs on a quiet machine (load average under 2), and three more at the latest commit with the machine busier (7 to 11) that agree with them:

| | default backend | faster backend |
|---|---|---|
| Scrolling three rows a frame | 5.4 to 5.8 ms (99th percentile 8.5 to 10.9 ms) | 5.2 ms (8.7 to 10.3 ms) |
| A whole new screen every frame | 7.0 to 7.2 ms | 4.6 ms |
| A screen a frame, back and forth | 3.5 to 3.8 ms | 4.5 to 4.6 ms |

**What this means.** Milestone 0 asks for a frame under 6 ms at 2,500 visible cells while scrolling, with more than 95% of text from the cache. Scrolling three rows a frame serves 97.6% from the cache and takes 5.4 to 5.8 ms on the default backend and 5.2 ms on the faster one. **That part of the budget is met**, on the code that took 8.4 ms at 1,950 cells yesterday. The margin on the default backend is thin.

**What is over.** A scrollbar drag that shows a whole new screen every frame takes 7.0 to 7.2 ms on the default backend, because shaping the 256 new lines a frame allows costs more on this machine than on Linux. It is 4.6 ms on the faster backend. Lowering the number of new lines a frame would bring it under, at the price of text arriving later after a jump; that has not been done.

**What cannot be claimed yet.** The budget is written for a frame with the semantic shadow on. The shadow is not built, so its cost is not in these numbers.

**Not measured:** the renderer's own time, a real display. Nobody has used the playground by hand on the Mac, where the column menu, the search bar and flipping a yes-or-no cell are new since the last time it was opened there. The frames were not rendered to images there again after the paint change; on Linux they are identical to the pixel.

## 2026-11-26: a space flips a yes-or-no cell

- Space on a cell of a yes-or-no column flips it instead of starting to type: true becomes false, and false or an empty cell becomes true. It is one edit through the source, so undo takes it back. In any other column a space is typed as before. `GridState::toggle_cell` does it without the key.
- A test flips a false cell twice, fills an empty one and undoes it, and types a space into a text cell. Both backends.

## 2026-11-26: a search bar

- Command-F opens a search bar over the top right of the cells. Typing shows only the rows that hold the text in some text column, ignoring case and accents, and the bar says how many rows that is. Enter goes to the rows found and keeps the search; Escape in the bar closes it and shows every row again (`docs/keys.md`).
- The search is the query's own `search` text, which the pipeline already ran, so sorting, grouping and pins apply to what is found. `GridState::set_search` sets it without the bar.
- The bar sits beside the cells in the view, not inside them, so keys typed in it are not also the grid's. A test types in it, presses the grid's own keys there, and checks the rows and that no cell changed, on both backends.
- Tried in a real window on Linux on the playground's 100,000 rows: "zurich" finds the 14,225 rows in Zürich. Not tried on the Mac.

## 2026-11-26: a menu for columns and cells

- A secondary click on a column title or a cell opens the component library's context menu: sort ascending or descending (the current one is checked), clear the sort, pin the columns up to this one, unpin, fit the column to its text, hide it, show hidden columns, cut, copy and paste. Entries that would do nothing are disabled. A secondary click on a cell outside the selection selects it first; inside the selection it leaves the selection alone.
- Every entry is an action the view answers, so a host can bind keys to them or use them from its own menus (`docs/keys.md`). `GridState` gained `sort`, `sorted` and `hidden_columns`.
- Checked in a headless window by a test that opens the menu and runs each action, on both backends, and in a real window on Linux: the menu opens under the pointer and choosing "Sort descending" sorts the column and closes it. Not tried on the Mac.

## 2026-11-26: a frame at the budget's size takes half the time

Three changes to how cells are painted, all in this repository. The entry of 25 November said nothing left in this repository's code would close the gap to the frame budget. **That was wrong:** two of the three things below were this code's own waste.

- **Shaped lines are shared, not copied.** A shaped line is a few kilobytes wide, most of it room for decorations a cell never has. The cache held them by value, so every growth of its table moved megabytes, and it handed out a copy for every cell painted. It now holds and hands out a pointer. This is what the long frames were: the 99th percentile fell from 18 ms to 7 ms.
- **A band's text goes into one layer.** The library paints each line of text inside a layer of its own, and finding each layer's place among what is already painted was about a third of a frame at 2,500 lines. The cells of a band (the scrolling cells, each pinned band, the titles) do not overlap, so the grid opens one layer for a band and paints its glyphs into it. The plain and grouped frames come out identical to the pixel; in the pinned frame 15 pixels differ by one level in 2.2 million.
- **A cell drawn again keeps its line.** Lines are also kept by row ID and column for one version of the table's data, so a cell that was on the screen a moment ago is not read, formatted and looked up by its text again. An edit starts a new version; the lines kept by text stay, so nothing is shaped again. A test reads back what each cell was drawn with after an edit, an undo, a redo and a sort.

`frames`, 2,496 cells a frame, the grid's share before the renderer, two-core Linux machine, three runs of 290 frames:

| | default backend, before | default backend, now | faster backend, now |
|---|---|---|---|
| Scrolling three rows a frame | 7.8 ms | 3.7 to 3.9 ms | 4.1 to 4.3 ms |
| A whole new screen every frame | 5.9 ms | 4.6 to 5.1 ms | 4.0 to 4.2 ms |
| A screen a frame, back and forth | 6.9 ms | 2.8 to 3.0 ms | 3.5 to 3.6 ms |
| 99th percentile, scrolling | 18 ms | 6.2 to 7.9 ms | 6.2 to 8.6 ms |

The default backend is now as fast as the faster one, because painting glyphs one by one gives up that backend's own way of painting a run, which was most of its lead. The budget is under 6 ms on the Intel Mac, which ran the earlier code about 1.3 times slower than this machine; by that ratio scrolling would be about 5 ms there. **That is an estimate. It has not been measured on the Mac:** a first attempt ran while the machine's load average was between 20 and 100 and its numbers mean nothing.

The fallback named in the plan, rows kept as retained elements, is not built and on these numbers is not needed.

`frames` takes the number of rows and frames as arguments.

## 2026-11-26: builds on the optional faster backend

- `grid-gpui` has a `fast` feature that builds the view on the component library's optional faster backend. It is off by default, and a host turns it on for its whole build or not at all, so the editor has the same feature.
- All 49 tests pass on both backends. The shared CI job builds with every feature, which is the faster backend; the headless job builds the default one, so every pull request is checked on both.
- Three tests leaned on every frame being built from scratch, which the faster backend does not do: it draws a view again from its last frame unless the view was told something changed. They now tell the view, as a running window does when it asks for another frame, and move the clock on for the scrollbar, which redraws a drag at most so many times a second.
- `frames` now draws 2,496 cells, the size the budget is set for (it drew 1,950). On the two-core Linux machine, mean of 290 frames:

| | default backend | faster backend |
|---|---|---|
| Scrolling three rows a frame | 7.8 ms | 5.4 ms |
| A whole new screen every frame | 5.9 ms | 4.3 ms |
| A screen a frame, back and forth | 6.9 ms | 4.6 ms |

The faster backend takes about 30% off a frame as the grid stood. This is the backend alone, with the grid still painting every visible cell each frame; rows kept as retained elements are not built. Not measured on the Mac.

Earlier entries: [`status-2026-11-25.md`](status-2026-11-25.md).
