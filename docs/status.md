# Status

Newest first.

## 2026-12-08: the five medium findings fixed

The five medium findings of the QA pass (QA-005, QA-007, QA-012, QA-013, QA-014) are fixed, each with a regression test; their tests are no longer ignored, and `QA_FINDINGS.md` marks them fixed.

- **Many open groups** (QA-005). `execute` indexes the paths an `Expansion` lists once, in the new `grid_core::OpenGroups`, with a hash that agrees with `Value::same_path` (every not-a-number alike, both zeros alike), and compares each group only with the paths sharing its hash. 40,000 listed groups take 26 ms in the `costs` example, 1.9 s before. `OpenGroups::compared` counts the comparisons, so a test checks the work done without a clock.
- **Repeated column IDs** (QA-007). `Table::new` and `Table::with_limits` give a column whose ID an earlier one has the first free ID of `a 2`, `a 3` and so on, so every column can be sorted, filtered, edited and selected by ID.
- **Resizing a row of a uniform axis** (QA-012). `Axis::Uniform` keeps resized items as a sorted list of exceptions (`grid_layout::Resized`), so one resize on ten million rows costs one entry, not 120 MB. Offsets and hit tests are arithmetic plus a binary search over the exceptions; the axis becomes variable once more than half its items are resized, and an item resized back to the axis size is forgotten. Rule 9 holds: a uniform axis holds state only for the items resized.
- **Not-a-number groups** (QA-013). Opening a group removes its path the way grouping matches paths, so a closed not-a-number group opens again.
- **Queries the data cannot answer** (QA-014). `GridState::set_query` and `GridState::group_by` run the query first; one naming a column the table lacks is refused with `GridEvent::Refused`, and the view keeps its query and rows, as filters already did.
- Tests: `crates/grid-core/tests/groups.rs`, `crates/grid-layout/tests/resized.rs` (every answer of a resized uniform axis against a variable axis of the same sizes, at sizes zero and fractional, and at the far end of a trillion rows), new cases in `crates/grid-query/tests/robustness.rs` and `crates/grid-gpui/tests/app_flow.rs`. `a_refused_day_leaves_the_earlier_one` in `crates/grid-gpui/tests/filter_dates.rs` relied on `set_query` taking a query on a missing column; it now checks that such a query is refused and the day can still be moved.
- API: `Axis::Uniform` has a third field, `resized`; code that builds the variant by name instead of with `Axis::uniform` must add it. `grid_core::OpenGroups` and `grid_layout::Resized` are new.
- Pipeline: the grouping stage changed. One million rows, release build on the Linux machine, one run, against `main` run alongside: no query 28 ms (28 ms on `main`); sort by integer 71 ms (69); sort by two keys 109 ms (106); sort by text 545 ms (502); group with sum and average 53 ms (52); checklist of 10,000 names 3.4 ms (3.3); integer facet 102 ms (91); search 22 ms (21). The bench groups only collapsed, so the grouping change does not show in it; the differences are run-to-run variation, since no other stage changed.
- Code and specification: `docs/spec/view.md` now says how a uniform axis keeps resized items; the code was right and the specification said nothing of it.

## 2026-12-08: five panics and a slow checklist fixed

The five high findings of the QA pass (QA-001, QA-002, QA-003, QA-004, QA-008) and QA-009 are fixed, each with a regression test. Their tests in `crates/grid-query/tests/robustness.rs` and `crates/grid-formats/tests/stress_io.rs` are no longer ignored, and `QA_FINDINGS.md` marks them fixed.

- **Row IDs at the top of their range** (#34, #35). IDs run from 1 to `u64::MAX - 1`. Once they run out, `Table::push` and inserts in a batch are refused with `SourceError::Limit("row IDs")` instead of overflowing or handing out an ID twice; restoring `RowId(u64::MAX)`, which no insert hands out, is refused the same way. `Table::restore` no longer spends a fresh ID, so restoring a row when IDs have run out still works.
- **Pages.** A `PageRequest::Range` whose start is past its end is an empty page, and `PageRequest::After` with a limit near `usize::MAX` runs to the end; both panicked.
- **Date-time offsets** (#36). An offset is one or two digits of hours and of minutes, minutes below 60 and at most 18:00 either way; anything else is a parse error. A long offset overflowed, and `+99:99` was taken.
- **Checklists.** `Filter::OneOf` looks its values up once (text in the dictionary, integers and floats in a set) and tests each row once; before, it made a pass over every row for each value.
- Tests: `crates/grid-core/tests/ids.rs`, `crates/grid-query/tests/hostile_pages.rs`, `crates/grid-query/tests/checklist.rs` (a checklist keeps what one equality per value keeps, on every column type, and a long checklist over many rows), and a case in `crates/grid-formats/tests/dates.rs`.
- Pipeline: the filter stage changed. One million rows, release build on the Linux machine, one run: two new bench cases, a checklist of 10,000 names 2.3 ms (7.2 s before) and of 10,000 integers 16 ms (15.5 s before). The other cases are within run-to-run variation of the last entry: no query 22 ms; sort by integer 57 ms; sort by two keys 86 ms; sort by text 408 ms; numeric filter 1.6 ms; text contains 22 ms; search 19 ms; group with sum and average 42 ms; text facet 13 ms; integer facet 75 ms; find 22 ms; summary 13 ms.
- Code and specification: no disagreement found; the specification does not bound row IDs or offsets, and these limits are stated in the code's documentation.

## 2026-12-08: review and QA of 1.0.0

A review and QA pass over `main`, with stress and end-to-end tests added as test code. `QA_FINDINGS.md` logs 21 findings (none critical, 5 high, 5 medium, 11 low), with one file per severity under `docs/qa/`. Wrong answers and panics have a test marked `#[ignore]` with the finding's ID, so CI stays green and each runs with `-- --ignored`. No test reads the clock: the three costs (QA-004, QA-005, QA-017) are measured by the new `costs` example (`cargo run --release -p grid-query --example costs`).

- **High.** A page request whose range is reversed, or whose limit is near `usize::MAX`, panics `MemorySource::fetch`. Restoring `RowId(u64::MAX)` panics, and in a release build makes the next insert reuse that ID (#34, #35). A checklist of 10,000 values over 200,000 rows filters in 2.8 s, since a set filter tests every row once per value. A date-time with a long offset panics the parser (#36).
- **Medium.** Many open groups flatten in time that grows with their square; two columns may share an ID; resizing one row of a uniform axis makes per-row state; a closed not-a-number group cannot be opened again; a query on an unknown column empties the grid without a refusal.
- **Tests.** `crates/grid-query/tests` `stress.rs` (every type sorted both ways on the radix path, deep and wide filters, wide tables, many groups, every pipeline stage at 200,000 and, ignored as heavy, two million rows), `robustness.rs` (hostile pages, IDs, queries and edits) and `qa_semantics.rs`; `crates/grid-interact/tests/sequences.rs` (seeded histories of edits, refused batches, undo and redo checked against every state they went through); `crates/grid-formats/tests/stress_io.rs` (large and hostile import, paste, parsing and export); `crates/grid-layout/tests/stress_layout.rs` (a trillion rows); `crates/grid-gpui/tests/app_flow.rs` (the grid driven end to end, and in rapid sequences on 100,000 rows).
- Passing as well: the histories confirm that undo and refused batches put rows back in place (#51 is fixed on `main`).
- Pipeline: no code changed. The `costs` example in release: a 10,000-value checklist over 200,000 rows 2.8 s, 40,000 open groups 1.9 s, a text "less than" 34 ms against 0.29 ms for "equal to".

Earlier entries: [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-06.md`](status-2026-12-06.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-25.md`](status-2026-11-25.md).
