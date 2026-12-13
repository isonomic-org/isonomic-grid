# Status

Newest first.

## 2026-12-13: lines between rows and columns, and borders on cells

- **The view.** `GridView::set_grid_lines(GridLines::new(horizontal, vertical))` turns the lines under rows (on by default) and at the right of each column (off by default) on and off; a scrolling column's line is kept out from under pinned columns, and there is one per column in view. The header's bottom line, the lines along pinned bands and a group row's line stay; a group row's line takes `GridTheme::group_lines`, the lines' color unless set. A line is a whole number of device pixels, the fewest that is at least one, so one device pixel at a scale of 1.5. `GridView::set_cell_borders(rule)` borders the sides of cells a rule over row ID and column ID names (`CellBorders`), clipped like the cell; `clear_cell_borders` takes them away. Stripes were already by view position; they count every row in view, group rows included.
- **Not built.** Right-to-left layout (and so mirrored pinned edges); borders by predicate through style rules (the rule is a host closure); a group footer's separator (there are no footers). No screenshots taken; not checked by hand on the Intel Mac.
- **Tests.** `crates/grid-gpui/tests/grid_lines.rs` (6): a line under each row drawn and none between columns by default, one more for a pinned column; lines off leave the header's line, vertical lines are one per column, a column of no width still has one; an empty table draws the header's line; stripes stay by position through a sort; a border rule draws on its row before and after a sort and clears; group rows' line color defaults to the lines' and can be set. A unit test: a hairline is one device pixel at 1.5, two at 2.5.

## 2026-12-13: column sizing, and fitting columns to the width

- **Headless.** `grid_core::ColumnSizing` on `ColumnSpec` (builders `width`, `flex`, `fit_content`, `min_width`, `max_width`), in rems. `grid_layout::flex_widths` shares the free width among flexible columns by factor within their bounds, giving what a capped column cannot take to the others; `fit_widths` scales every column to a width keeping proportions. Neither divides by zero nor reads a width that is not a number.
- **The view.** Flexible columns are laid out each frame from the grid's width and follow the window; fixed ones keep theirs. `set_width` holds a width to the column's bounds (2 to 500 rems, or the column's own) and makes a flexible column fixed. A column declared to fit its text is fitted when first shown. The column menu has "Fit all columns to the width" and "Keep columns fitted to the width" (`FitAllColumns`, `KeepColumnsFitted`, `GridState::fit_to_width`, `set_fit_width`). Saved views keep the factors set by column ID and the keep-fitted flag; saved widths for columns the table lacks are skipped and said, and widths out of bounds are held to them.
- **Tests.** `crates/grid-layout/tests/sizing.rs` (13): factors 1, 1 and 2 in 400 give 100, 100 and 200; a maximum of 150 gives the rest to the others; minimums that do not fit stay; zero, infinite and not-a-number widths; widths of 100, 100 and 200 fitted to 800 give 200, 200 and 400; a minimum of 150 in 300; every maximum reached leaves the rest; 2,000 columns into 100 pixels at their minimums; one width of 2,000 changed in place. `crates/grid-gpui/tests/sizing.rs` (9): the window widened grows flexible columns and leaves the fixed one; densities leave widths; a set width makes a flexible column fixed; not-a-number leaves a width, 0.5 gives 2 rems, 1e30 the maximum; a saved view's factors, lost columns and widths; fit to width fills the grid with pinned columns, keeps fitting on resize and stops; a narrow grid fits at minimums; a column fitted to its text. `crates/grid-core/tests/view_state.rs`: the new fields round-trip and are left out when unset.
- **Not built or not tested.** Starting widths by column type (every type starts at 10 rems). Fitting all columns to their content (one column fits from its menu or edge). Not looked at by hand on Linux or the Intel Mac, and no screenshots at the three densities.

## 2026-12-13: rows selected with a column of boxes

- **The view.** `GridState::set_row_checkboxes(true)` draws a column of boxes before the cells, pinned at the start; the cells are laid out in the rest. A press on a row's box ticks it, Shift runs from the row last ticked, Command with Shift and Space ticks the active row, and the box on the titles' row selects every row the view matches or clears them all. The rows are a `RowSelection` by ID (`row_selection`, `set_row_selection`, `toggle_row_selected`, `select_all_rows`, `clear_row_selection`, `row_selection_count`, `all_rows_state` giving a `CheckState`), apart from the cell selection; selecting all lists no row. Ticked rows take the selection's wash; delete and move rows act on them when any is ticked; rows deleted leave an explicit set. A read-only grid ticks rows too. The pointer is the pointing hand over a box, which takes the hover wash. Assistive technology hears each box as a checkbox, "Select row N" or "Select all rows", mixed when some rows are, and a ticked row as selected.
- **Not built.** Boxes on group rows, rows a rule makes unselectable (the disabled box), the box's press and focus states, and an explicit set's count under closed groups. Not checked by hand on the Intel Mac; no screenshots taken.
- **Tests.** `crates/grid-gpui/tests/row_checks.rs` (7): the column moves the cells and draws a box per row; a press ticks, Shift runs from the last (rows 2 to 5); the header's box selects all as "all but none", then mixed after one is unticked (9 of 10), then all, then none; rows stay selected by ID through a sort and are counted under a search; deleting takes the ticked rows and forgets them; a read-only grid ticks rows, and the key ticks the active row; boxes are named checkboxes, the header's mixed. `grid-interact`: toggling a row twice puts it back.

## 2026-12-13: 1.0.0

- **The release.** The workspace is at version `1.0.0`, the code of 1.0.0-rc.15 unchanged. `CHANGELOG.md` has its entry; `docs/release-notes-1.0.0.md` says what 1.0 holds, promises and leaves for later. `INTEGRATION.md` pins the crates to the tag `v1.0.0`, and `README.md` (Stability) points at the notes.
- **Grid QA on macOS.** `.github/workflows/grid-qa.yml` runs on a pull request from a `release/` branch of this repository (any other pull request skips it), on GitHub's Linux, Windows and macOS machines, and its hand-started run has a `macos` box (off by default) that adds macOS. The nightly run stays on Linux and Windows. `xtask`'s checks of the workflow's shape say so, and their reader of its keys now skips indented comments. On 12 December the nightly run passed every scenario on Linux and Windows at the commit of 1.0.0-rc.15.
- **Grid QA fixes.** The demo's test runs its `main` with no test harness, since macOS makes the window platform on the main thread only; the QA workflow checks read the file with Windows line ends too, assert `default: false` inside the `macos` input itself, and test the readers they use.
- **Code and specification.** No behavior changed.

## 2026-12-10: 1.0.0-rc.15

- The workspace is at version `1.0.0-rc.15`; `CHANGELOG.md` says what changed since 1.0.0-rc.14.

## 2026-12-10: column types, filters, compares and aggregates may gain variants

- **The API.** `ColumnType`, `Filter`, `Compare` and `AggregateFn` (`grid-core`) are `#[non_exhaustive]`, so a column type, a named filter or an aggregate added after 1.0 is not a breaking change. A host's `match` on one of them ends with a wildcard arm. `ColumnSpec::type_name` (with a builder of the same name) names the registered type a custom column holds; it is `None` by default, left out of the JSON when `None`, and only kept for now.
- **The executor.** `grid-query` refuses a filter, compare or aggregate it does not know with `SourceError::Unsupported` before any row is read, in `execute`, `check`, `pivot` and so `MemorySource`; `aggregate` alone, with no error to give, gives null.
- **The view.** A column type it does not know is read as text and its cells are read-only; a figure of an aggregate it does not know is left out of a group row, and a pivot's column for one is titled by its column alone.
- **Formats.** A column type it does not know imports as text.
- **Code and specification.** No behavior changed for the existing variants. `docs/integration-paged.md` lists the four enums among those a source answers with an error when it does not know a variant.

## 2026-12-09: 1.0.0-rc.14

- The workspace is at version `1.0.0-rc.14`; `CHANGELOG.md` says what changed since 1.0.0-rc.13.

## 2026-12-09: five enums may gain variants

- **The API.** `DatePreset` (`grid-core`), `Move` and `Mark` (`grid-interact`), `Hit` (`grid-layout`) and `ViewRow` (`grid-query`) are `#[non_exhaustive]`, so a variant added after 1.0 is not a breaking change. A host's `match` on one of them ends with a wildcard arm.
- **The view.** A variant it does not know degrades: a date span is labelled "Date range", a press on an unknown part of the view does nothing and opens the menu for no column, a cell with an unknown mark draws none, and a row of a kind it does not know is left out where only data or group rows count (export, a row's tree depth, a group's figures).
- **Tests.** Matches over rows in the tests of other crates end with a wildcard; where a test lists every row, a row of another kind shows as itself and fails the comparison.
- **Code and specification.** No behavior changed.

## 2026-12-09: the public API before 1.0

- **Docs.** Every library crate warns on a public item without docs (the component library's crate, which only re-exports, has the lint too); the documentation builds with warnings denied (a link from `grid_query::aggregate` to a private helper is gone). Each crate's front page example still runs against the current API.
- **Examples.** Runnable examples on `Table`, `ViewQuery`, `PagedSource` (a source that hands requests to a worker of the host's), `GridViewState` (an empty or newer saved view reads), `MemorySource` (edits all or nothing), `DelayedSource`, `GridState::new`, `GridState::paged`, `GridView::new` and `GridTheme`. The view's run in a headless window, so `cargo test --workspace` runs them; only the front page's, which opens a real window, is compiled and not run.
- **Visibility.** The public items of every crate, their fields and re-exports were gone through against the examples, tests, the demo, the host check and the integration guides. Nothing a host uses changed. `GridView::painted_cells`, `take_line_counts`, `take_line_peak` and `deferred_lines` (renderer counts for timing), `GridState::marks_mut` (marks changed through it fall out of step with `send_changes`) and `grid_layout::SumsBox` are `#[doc(hidden)]`: they still work and are left out of the stability promise. What the last frame drew (`drawn_text`, `cell_bounds`, `header_point` and the rest) moved from `view.rs` to `drawn.rs`, and `GridEvent` from `state.rs` to `event.rs`, to keep the files under the size limit; their paths from the crate root are the same.
- **Stability.** `README.md` says what 1.0 promises: semantic versioning; non-exhaustive enums and structs, constructors and literals ending in `..Default::default()` so types can grow; saved views that read across versions; the shared semantics; and what is not covered (hidden items, the wording of messages, pixel output, performance). The oldest toolchain is Rust 1.98.
- **Tests.** `crates/grid-core/tests/view_state.rs`: a saved view as this version writes it (`tests/data/view_state_1_0.json`) reads as the same view.
- **Changelog.** 1.0.0-rc.5 to 1.0.0-rc.8 moved to `docs/changelog-1.0.0-rc.8.md`.

## 2026-12-09: a performance baseline for 1.0

- **The baseline** (`crates/grid-formats/examples/perf`, `cargo xtask perf`). Scroll, sort and edit at 100,000 and 1,000,000 rows of 30 seeded columns, each the median of 5 runs and a ratio to R, the time to sum 1,000,000 integers in a plain vector (no code of the grid's, so R does not move when the grid does), measured in the same run. Scroll is one frame's work for 200 viewports at seeded offsets: the layout's visible rows and columns, each cell's place, its value through the view row and its text in the column's format. Sorts by an integer key and by a mostly distinct name, first (just after a new word) and later. Edits under a filter and a sort: one cell, a paste of 100 by 10 cells and a fill of 1,000 down, and the undo of each, each followed by the view worked out again. `cargo xtask perf` runs it in a release build, never fails on a time, and refuses sizes, runs and frame counts out of range. The `frames` example now prints R and each mean's ratio to it.
- **Numbers** (8-core arm64 Linux, R = 0.555 ms; `docs/perf-baseline.md` has every line). At 1,000,000 rows: a frame's cells 0.71 ms (1.27 R), sort by integer 66 ms (118 R), first text sort 499 ms (899 R), later text sort 70 ms (127 R), a cell edit with the view again 40 ms (71 R), a 1,000-cell paste or fill 40 ms (73 R) and its undo the same. At 100,000 rows everything is under 3 ms but the first text sort, 31 ms. `frames` at 1,000,000 rows: 4.0 to 4.3 ms scrolling three rows a frame (7.1 to 7.2 R), 5.1 to 5.4 ms a screen a frame (8.6 to 9.2 R).
- **Budgets** (B16). Sorts by a number, first and later sorts of text are met at 1,000,000 rows with room. The mean frame is under 6 ms on this machine and thin on the Intel Mac the budget is set for; the 99th percentile frame is 8.3 to 10.3 ms when new text comes in, so that part is not met. B16 sets no budget for edits; from 100,000 rows the query an edit sets off runs off the window's thread.
- **Tests.** The example's tests (6): a frame reads the same cells at 2,000 and 20,000 rows over the same offsets; the top of the view reads 120 rows of the 20 columns that fill it, and their text; a paste and a fill write 1,000 cells, no new rows, the view is worked out after each and after its undo, and undo puts every value back; an edit moves its row in the view it gives back; a new word after a first sort makes the next text sort rank the words again; the reference sums every number.
- **Code and specification.** `docs/spec/view.md` (B16) named `cargo xtask report`, which did not exist; it now names `cargo xtask perf` and the baseline.

## 2026-12-09: a big table's rows keep up with edits

- **The view** (`background.rs`). An edit that starts a run of the query again counts as a restart; past two (`MOST_RESTARTS`), further edits let the run under way end over the table it began with. Its rows are then shown in step with the table as it is (each row where it is now, rows deleted left out, edited cells showing their values; rows added wait for the next run), the grid handles them as any new rows (the selection held by row ID, pins kept within the rows, `Changed`), the run starts again for the table as edited, and `Computing::Finished` is emitted. Before, edits faster than a run kept it from ever finishing.
- **Refusals.** `row_move_refusal` gives a lasting reason before a passing one: the table is read-only, then the view is sorted, grouped or a tree, and only then its rows are being worked out. A row drag on a read-only big table during a background filter said the rows were being worked out, as if it would work later.
- **Tests.** `tests/background_edits.rs`: at each finish, rows run behind included, the row selected is the one chosen, wherever it moved; a read-only table says so while its rows are worked out and after; six edits not waited for cancel the run twice, not five; once parked, the rows equal those worked out at once, and two runs finished.
- **Code and specification.** `docs/spec/background.md` (Said) says what is built.

## 2026-12-09: a title's point with no rows; detail bands on a pivot

- **The view.** `GridView::header_point(column)` places the point from the columns in view, not the first row's cell, so it is on its column over an empty table too, and `None` for a column scrolled out of view.
- **Tests.** `tests/columns.rs`: a title's point is on its column with rows or none, and a press there sorts it. `tests/detail_pivot.rs`: on a pivot of three row fields, a row whose tree arrow is in a later column keeps the detail arrow's whole press area, its first cell says nothing of the tree and its key column says it is open.

## 2026-12-09: cells of rows loaded after their edit

- **Headless** (`grid-query/src/paged/edits.rs`). `PagedRows::send_known` keeps a pending patch for a cell of a row not loaded, with the old value it was given, as for a loaded cell. A block that loads before the source answers shows the edit; a refusal is held as a loaded cell's is, so the block shows the value refused and the grid keeps the cell marked failed until it is dismissed, which puts back what the source holds. A gather pairs the end it finds with the request of the page that found it, so pages that come back out of order cannot take an older end for a newer one.
- **Tests.** `crates/grid-gpui/tests/paged_unloaded_edits.rs` (13): a refused clear of a whole column, scrolled to the end, shows the last row's value refused, marked failed with the reason, and dismissing puts back the source's value (fails before this change). `grid-query/tests/paged_held.rs`: a row that loads before the source answers shows the edit, and the batch lists the cell with the old value given; two refused batches of 20,000 cells of rows not loaded settle quickly, each patch found by its cell, not by a search of every batch.
- **Code and specification.** `docs/integration-paged.md` says what is built.

## 2026-12-09: the component library at 94ece24

- `crates/ui` and the one-copy host in `qa/host` pin the component library at 94ece24, five commits past ef4cf32: the former component names are gone (`Clipboard`, `Kbd`, `Sheet` and the window's sheet methods), with text roles added. The grid named none of the removed ones, so no code changed. `qa/host/check.sh` finds one copy of the library.
- **Code and specification.** No behavior changed.

## 2026-12-09: 1.0.0-rc.13

- The workspace is at version `1.0.0-rc.13`; `CHANGELOG.md` says what changed since 1.0.0-rc.12.

Earlier entries: [`status-2026-12-09-9.md`](status-2026-12-09-9.md), [`status-2026-12-09-8.md`](status-2026-12-09-8.md), [`status-2026-12-09-7.md`](status-2026-12-09-7.md), [`status-2026-12-09-6.md`](status-2026-12-09-6.md), [`status-2026-12-09-5.md`](status-2026-12-09-5.md), [`status-2026-12-09-4.md`](status-2026-12-09-4.md), [`status-2026-12-09-3.md`](status-2026-12-09-3.md), [`status-2026-12-09-2.md`](status-2026-12-09-2.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08-4.md`](status-2026-12-08-4.md), [`status-2026-12-08-3.md`](status-2026-12-08-3.md), [`status-2026-12-08-2.md`](status-2026-12-08-2.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-06.md`](status-2026-12-06.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-25.md`](status-2026-11-25.md).

