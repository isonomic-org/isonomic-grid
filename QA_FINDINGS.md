# QA findings

Bugs and issues found by QA, newest first within each section. Each entry has
an id, a title, a severity (critical, high, medium, low), the area, the
platform it was seen on, exact repro steps, what was expected and what
happened, the file and line, and a video or frame where there is one.

## Summary

| Severity | Open |
| --- | --- |
| critical | 0 |
| high | 0 |
| medium | 1 |
| low | 3 |

## End-to-end runs

Found by the grid's end-to-end run (`cargo run -p grid-gpui --example e2e`,
`qa/ci/README.md`). Its 21 scenarios cover the demo's own steps, load, scrolling and
virtualization, sort, search, column filters, find, grouping, selection,
range drags, keyboard navigation, editing, undo, the clipboard, rows and
fills, column resize, reorder, pinning, hiding, the context menu and the
selection held by row. On Linux arm64 with the real renderer every scenario
passes: the findings below come from the frames the run marks for a look by
eye. The run's window is 980 by 560 points, the size of the screenshot
example.

### UI-4: imported amounts lose the decimals they were written with

- **Severity:** low
- **Area:** formats, import
- **Platform:** Linux arm64; every platform, as import is headless
- **Repro:**
  1. `cargo run -p grid-gpui --example e2e -- --videos demo`, or
     `cargo run -p grid-gpui --example demo -- --window`.
  2. Read the amount column.
- **Expected:** amounts written `1250.50`, `2400.00` and `320.00` read the
  way they were written, or at least alike, with two places.
- **Actual:** `1250.5`, `2400`, `320`, `89.9` beside `610.25`: the column is
  inferred as a float with no format, so each value shows its shortest form.
  Inference tries integer, float, yes-or-no and dates, never decimal, which
  would keep the places.
- **File:** `crates/grid-formats/src/import.rs:10` (`infer_type`).
- **Video:** [`docs/images/qa/demo-amounts-lose-places.mp4`](docs/images/qa/demo-amounts-lose-places.mp4)
  (the amount column throughout).

### UI-3: the context menu runs past the bottom of a short window

- **Severity:** medium
- **Area:** view, context menu
- **Platform:** Linux arm64 (offscreen renderer); not yet seen on macOS or Windows
- **Repro:**
  1. `cargo run -p grid-gpui --example e2e -- --videos menu`, or open the
     playground in a window 560 points high, or the demo
     (`cargo run -p grid-gpui --example demo -- --window`, 420 points high).
  2. Secondary click the Orders title, or any cell.
- **Expected:** every entry of the menu can be reached: the menu fits the
  window, scrolls, or opens upward.
- **Actual:** the menu is taller than the window. It is moved up to the
  window's top, and its last entries, "Insert row below", "Delete rows" and
  "Fill down", lie below the window's bottom edge and cannot be pressed
  ("Insert row above" is cut through). The same happens from a cell.
- **File:** `crates/grid-gpui/src/menu.rs:58` (`build_menu`: 21 entries in
  one list, with no limit on its height).
- **Video:** [`docs/images/qa/menu-past-the-window.mp4`](docs/images/qa/menu-past-the-window.mp4)
  (two frames a second; the title's menu from 0:00.5, the cell's from 0:03).

### UI-2: the search bar covers the first row's last cells

- **Severity:** low
- **Area:** view, search bar
- **Platform:** Linux arm64 (offscreen renderer)
- **Repro:**
  1. `cargo run -p grid-gpui --example e2e -- --videos search`, or in the
     playground press Command-F (Control-F off macOS) and type `zurich`.
- **Expected:** the rows found can all be read while the bar is open: the
  bar sits outside the cells, or the cells start below it.
- **Actual:** the bar floats over the top right of the cells: the first
  row's Since and Active cells, and part of the Since and Active titles, are
  hidden under it until the bar closes.
- **File:** `crates/grid-gpui/src/view.rs:430` (the bars are placed
  absolutely just under the header, over the cells).
- **Video:** [`docs/images/qa/search-bar-over-the-first-row.mp4`](docs/images/qa/search-bar-over-the-first-row.mp4)
  (two frames a second; the bar is open from 0:00.5 to 0:02).

### UI-1: row counts in the status bar are not grouped

- **Severity:** low
- **Area:** view, status bar
- **Platform:** Linux arm64 (offscreen renderer); every platform, as the text
  is built the same way
- **Repro:**
  1. `cargo run -p grid-gpui --example e2e -- load search`, or open the
     playground.
  2. Read the status bar; then search for `zurich`.
- **Expected:** counts this large read at a glance: "100,000 rows",
  "14,225 of 100,000 rows".
- **Actual:** "100000 rows" and "14225 of 100000 rows".
- **File:** `crates/grid-gpui/src/status_bar.rs:52` and `:84` (the counts
  are printed as plain integers).
- **Video:** [`docs/images/qa/search-bar-over-the-first-row.mp4`](docs/images/qa/search-bar-over-the-first-row.mp4)
  (bottom left, throughout).
