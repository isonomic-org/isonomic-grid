# Status

Newest first.

## 2026-12-07: number formats, export, limits and the shared semantics as cases

The headless remainder of the read-only grid (M1 in `docs/spec/plan.md`), and the view showing it.

- **Exact ordering.** Decimals compare by exact value whatever their scales (1.5 equals 1.50, and two amounts a float cannot tell apart differ), in sorting, grouping and filters. Date-times, durations, dates and choices compare as integers. References order as unsigned numbers in `compare`, the sort and the filters; a negative number compared with a reference lies below every reference, a float compared with a reference reads the reference as unsigned, and a reference operand above the largest signed integer lies above every integer in an integer column. This closes #41, #42 and #44.
- **Limits** (`grid_core::limits`, the table in B19). A filter nested deeper than 16 levels is refused with an error instead of overflowing the stack (#58). The cell size limit counts a multi-choice cell at four bytes a choice (#39). A paste over 64 MiB is refused and changes nothing. A copy or an export carries at most a million rows and says when it left rows out: `Export::truncated`, and for a copy from the view a `GridEvent::Notice`. A cell paints at most 2,000 characters of its text, with an ellipsis; the editor and a copy have all of it.
- **Formats.** A column declares how its numbers are shown: plain, a fixed count of decimal places with or without thousands separators, a currency symbol, or a percentage. Integers and decimals are rounded exactly, half away from zero; a float is rounded from its binary value with exact ties to the even digit, so 0.125 at two places shows 0.12 (a column that needs decimal rounding holds decimals). `grid_formats::display_value` gives the text shown; `format_value` stays the plain text, which reads back to the same value. The view paints, fits and names group rows with the shown text; the editor starts from, and a copy carries, the plain text.
- **Export.** `grid_formats::export_delimited` writes rows and columns of a table in a given order as delimited text, with or without a header line, plain or as shown. `GridState::export_text` exports the view: the rows shown in their order, the visible columns in theirs, group rows left out.
- **Aggregates.** A distinct count joins the row count and the value count; it counts text by dictionary code and numbers as numbers, never comparing strings. The sum of a decimal column is exact, at the finest scale among its values, while it fits 128 bits; past that it falls back to a float.
- **The shared semantics as cases** (`grid_query::semantics`). Each rule of B21 is stated as a small table, a query and the result it must give: 37 cases over the eleven topics. `semantics::check` runs any executor through them and returns one line per case it gets wrong. The memory executor, the memory source and its paged fetch pass; executors written to break one rule each are caught, in `crates/grid-query/tests/semantics.rs`. What the cases do not state, because it is not built: a view's time zone and week start, a named locale collation, and the exact option of "contains".
- **Found by the cases and fixed:** a group whose key is not-a-number could not be opened or closed on its own, and a fetch of its rows returned none, because group paths were compared with `==`. Paths are now compared as group keys.
- Tests: `crates/grid-query/tests/exact.rs` and `semantics.rs`, `crates/grid-formats/tests/display.rs`, `crates/grid-gpui/tests/formats.rs`.
- Pipeline, one million rows, release build on the Linux machine, this branch against main (one run each): no query 32 ms (31); sort by integer 85 ms (78); sort by two keys 125 ms (117); sort by text 598 ms (554); numeric filter 2.0 ms (2.0); text contains 25 ms (26); search 21 ms (22); group with sum and average 56 ms (54). The sort's inner loops are unchanged; the differences are run-to-run variation. After the integer filter moved to 128-bit comparison: numeric filter 2.3 ms, the rest within run-to-run variation.
- Still open from the filter tests: #45 and #47 (not-a-number in filters). Not built in M1: grouped headers, density and theming choices, and the locale's number, date and currency formats.
- Code and specification: the specification already asked for all of this; no text of it changed.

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

Earlier entries: [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-25.md`](status-2026-11-25.md).
