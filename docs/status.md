# Status

Newest first.

## 2026-12-09: a paged grid's editor keeps its text while its row is not loaded

- **Editor over a paged source.** An open editor closed and dropped the typed text when its row was not loaded after a change: a new query from `GridState::set_query` or a sort, which empties the loaded rows, or scrolling far enough that the row's block was dropped from memory. It now stays open, held by row ID and column ID, and is not drawn (`Editing::is_shown` is false) until the row is loaded again, when it is back on the row, with the active cell, wherever the row now is.
- **When it closes.** Only when the row is known gone: the source reports it deleted (from elsewhere or by an edit batch it took), or the source's exact count is all loaded and the row is not among those rows; a hidden column closes it as before. A row filtered out of a large result that is not all loaded leaves the editor waiting; Escape closes it.
- **Commit.** Refused while the row is not loaded, with `GridEvent::Refused` and "the row being edited is not loaded", since the source window can only send cell edits for loaded rows (it needs the value before for undo); the editor stays open with the reason. A commit over a paged source finds its row by ID at that moment, never by position.
- Tests: `crates/grid-gpui/tests/paged_editor.rs` (a sort with a refused commit and the editor landing on its row, eviction by scrolling, deletion by the source while not loaded and while loaded, a search that leaves the row out of a large and then a fully loaded result).
- **Code and specification.** `docs/spec/view.md` B8 said the editor closes when its row is not loaded; the specification is changed to the behavior above.

## 2026-12-09: duration totals in their own unit

- **Aggregates** (`grid-query`). The sum and average of a duration column were floats of microseconds, so a grouped or whole-view total of 1 s and 2 s showed "3000000" where the cells show "1" and "2". Both are now durations: the sum is exact, a float of microseconds only past the range of a duration, and the average is rounded to the microsecond, half away from zero. Shown with the column's spec they read "3" and "1.5", as its cells do. Tests: `sums_of_numbers_stay_numbers` (with a sum past the range), `a_duration_column_totals_show_as_its_cells_do`.
- **Selection summary** (`grid-query`, `grid-gpui`). A summary over durations totals them the same way. A selection of durations with integers, floats or decimals no longer adds microseconds to plain numbers or compares them: its sum, average, minimum and maximum are null, and the status bar shows its count only. Tests: `durations_and_plain_numbers_are_not_added_together`, `the_status_bar_totals_durations_as_durations`.
- **Shared cases** (`grid_query::semantics`). The duration case now expects durations (`Duration(3)`, `Duration(2)`), and a new case checks that a negative mean rounds half away from zero. The memory executor is the only one that aggregates; a paged source refuses aggregates.
- **Code and specification.** `docs/spec/data.md` (Aggregates) and `docs/spec/view.md` (Status bar) say the above; the specification did not say what a duration total is, and the code is changed to give a duration.
- Pipeline: a duration column's sum and average take their own loop; other columns take the same path as before. `bench`, before and after on the Linux machine: group by city with sum and average 51.7 and 54.5 ms, summary of a whole column 15.4 and 15.8 ms, no query 26.5 and 30.9 ms (run to run noise; the bench has no duration column).
- **Specification layout.** The semantics shared by every executor (B21) moved from `docs/spec/data.md` to `docs/spec/semantics.md`, so both stay under the size limit; `CLAUDE.md` and the QA notes point there.

## 2026-12-09: a row with one empty field survives copy, export and paste (#37)

- **Writer** (`grid-formats`). `write_delimited` wrote a row whose only field is empty as a bare line break, which `read_delimited` skipped, so a one-column copy or export with an empty cell lost that row and a paste put the values after it one row up. Such a row is now written `""`. `export_delimited`, the text of a copy (and so the text the typed clipboard payload is tied to) go through it.
- **Blank lines.** `read_delimited` and import now share one rule: a blank line (nothing on it) is a row with one empty field in text one column wide and is skipped in wider text. Before, the reader skipped it in any text while import kept it in one-column text. A column with empty cells copied by another program as blank lines now pastes onto the same rows too.
- **Paste.** `Pasted::read` dropped a last line of empty fields, so a copy whose last row was empty pasted one row short; it now drops only a blank last line (a line break too many) and keeps `""` or a line of delimiters.
- **Tests.** `crates/grid-formats/tests/empty_fields.rs` (the issue's test, the written form, export and import, a copied column pasted row for row, the blank-line rule across reader, paste and import); `a_copied_column_with_empty_cells_pastes_onto_the_same_rows` in `crates/grid-gpui/tests/clipboard.rs` copies a column with empty cells and pastes it as text and with the payload. `reader_handles_quotes_and_line_breaks_at_the_edges` now checks blank lines in one-column and wider text.
- **Code and specification.** `docs/spec/data.md` gains a "Delimited text" row and its "Imported shape" row points to it; the code was changed to meet the specification's "paste of copied data is the identity", and the reader's blank-line rule, which the specification did not state, now matches import's.

## 2026-12-09: every decimal reads back from its plain form (#59)

- **Decimal text** (`grid-formats`). `parse_value` refused more than 28 digits after the point, so a decimal with a scale of 29 or more was written as text that did not read back, and copied, pasted or carried in the typed clipboard payload it was refused. The reader now takes any scale a `Decimal` holds (up to 255 places) whose digits fit the 128-bit mantissa, the one limit on both sides; more places, or digits past the mantissa, are still refused. Import infers through the same reader, so a long-integer column with fields of up to 255 places is a decimal. Display formats were already safe at every scale and are unchanged.
- **Tests.** `small_decimals_read_back` (the issue's), `every_scale_a_decimal_holds_reads_back`, `a_decimal_past_what_it_holds_is_refused` and `imported_decimals_take_every_place_a_decimal_holds` in `crates/grid-formats/tests/formats.rs`; `decimals_of_every_scale_survive_the_payload` (clip), `a_decimal_of_any_scale_shows_without_failing` (display); `decimals_of_the_largest_scale_compare_and_add_without_failing` in `crates/grid-query/tests/exact.rs` checks compare, sort and sums at scale 255 (they already held). `decimals_refuse_overflow_and_junk` refused 29 places; it now reads them and refuses 256.
- **Code and specification.** `docs/spec/data.md` gains a "Decimal text" row and its "Imported numbers" row now says 255 places; the code was changed to match the specification's "the text form reads back".
- Pipeline: no query stage changed, so no new numbers.

## 2026-12-09: 1.0.0-rc.2

- The workspace is at version `1.0.0-rc.2`, the second release candidate for 1.0.0; `CHANGELOG.md` says what changed since 1.0.0-rc.1. 1.0.0 follows once apps have integrated against it.
- The version number goes from `1.0.0` at 1.0.0-rc.1 to the lower `1.0.0-rc.2`; apps pin by commit or tag, as `INTEGRATION.md` says.
- No code changed, so no new numbers.

Earlier entries: [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08-4.md`](status-2026-12-08-4.md), [`status-2026-12-08-3.md`](status-2026-12-08-3.md), [`status-2026-12-08-2.md`](status-2026-12-08-2.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-06.md`](status-2026-12-06.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-25.md`](status-2026-11-25.md).
