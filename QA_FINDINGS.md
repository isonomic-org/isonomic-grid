# QA findings

A review and QA pass over `main` as of 8 December 2026 (1.0.0): stress tests at large row and column counts, long seeded sequences of edits and undo, deep and wide filters, large and hostile imports and pastes, layout at a trillion rows, and the grid driven end to end as an app would drive it.

Every finding but QA-006, QA-020 and QA-021 has a test that shows it, marked `#[ignore]` with the finding's ID so CI stays green; run one with `cargo test -p <crate> --test <file> -- --ignored`. Where an open issue already tracks the same defect, it is named.

## Summary

| Severity | Count |
|---|---|
| Critical | 0 |
| High | 5 |
| Medium | 5 |
| Low | 11 |
| **Total** | **21** |

| ID | Severity | Area | Title |
|---|---|---|---|
| QA-001 | High | Source contract | A page range whose start is past its end panics |
| QA-002 | High | Source contract | A page after a row with a limit near `usize::MAX` panics |
| QA-003 | High | Row IDs | Restoring the largest row ID panics, or in release duplicates IDs (#34, #35) |
| QA-004 | High | Filter performance | A checklist of many values tests every row once per value |
| QA-008 | High | Parsing | A date-time with a long offset overflows and panics (#36) |
| QA-005 | Medium | Grouping performance | Each group searches the whole list of open or closed groups |
| QA-007 | Medium | Schema | Two columns with the same ID are accepted |
| QA-012 | Medium | Layout memory | Resizing one row turns a uniform axis into per-row state |
| QA-013 | Medium | Grouping in the view | A closed not-a-number group cannot be opened again |
| QA-014 | Medium | View state | A query naming an unknown column empties the grid and says nothing |
| QA-006 | Low | Schema | Columns past the column limit are dropped without an error |
| QA-009 | Low | Parsing | Offsets over a day and minutes past 59 are accepted (#36) |
| QA-010 | Low | Export | Dates outside the years 0 to 9999 do not read back from plain export (#46) |
| QA-011 | Low | Display | A percent too large to scale is shown as a plain number |
| QA-015 | Low | Aggregates | Sum and average of choices, dates and booleans give numbers |
| QA-016 | Low | Filter semantics | Integers are compared with floats in floating point |
| QA-017 | Low | Filter performance | Text order tests fold every row's text |
| QA-018 | Low | Filter semantics | A text test on a choice column matches nothing |
| QA-019 | Low | Selection | Counting a range over every position overflows |
| QA-020 | Low | Import | Fields past the header and blank lines are dropped silently |
| QA-021 | Low | Import | Type inference: integers past 64 bits become floats; "nan" and "inf" make a column numeric |

## Findings

### QA-001: a page range whose start is past its end panics

- **Severity:** high. **Area:** source contract (`DataSource::fetch` on `MemorySource`).
- **Repro:** a `MemorySource` with 10 rows; `fetch(&FetchRequest { query: ViewQuery::default(), group_path: vec![], page: PageRequest::Range(5..2) })`.
- **Expected:** an empty page, or an error value (rule 1).
- **Actual:** panics with "slice index starts at 5 but ends at 2", in debug and release builds.
- **Where:** `crates/grid-query/src/memory.rs:144` clamps both ends to the length but not the start to the end; `memory.rs:158` slices.
- **Test:** `crates/grid-query/tests/robustness.rs`, `a_reversed_range_is_empty`.

### QA-002: a page after a row with a limit near usize::MAX panics

- **Severity:** high. **Area:** source contract.
- **Repro:** `fetch` with `PageRequest::After { row: <first row's ID>, limit: usize::MAX }`.
- **Expected:** the rows after it, to the end.
- **Actual:** "attempt to add with overflow" in debug; in release the sum wraps, the range ends before it starts and the slice panics.
- **Where:** `crates/grid-query/src/memory.rs:147`, `start + limit`; `saturating_add` would do.
- **Test:** `robustness.rs`, `an_unbounded_page_after_a_row_runs_to_the_end`.

### QA-003: restoring the largest row ID panics, or in release duplicates IDs

- **Severity:** high. **Area:** row IDs (rules 1 and 2). Tracked as #34 and #35; still present after the M3 batch path.
- **Repro:** `source.apply(&[Edit::RestoreRow { row: RowId(u64::MAX), values: vec![], before: None }])`, then `source.apply(&[Edit::insert(vec![]), Edit::insert(vec![])])`. Or `Table::restore(RowId(u64::MAX), &[])` then `push`.
- **Expected:** IDs stay unique and nothing panics; a restore of an ID that was never handed out may be refused.
- **Actual:** debug: overflow panic in `push`. Release: the batch path saturates `next_id` at `u64::MAX`, the next insert takes `RowId(u64::MAX)` again, and the table holds two rows with one ID (5 unique IDs among 6 rows in the test). A change received from another party can carry such an ID.
- **Where:** `crates/grid-core/src/rows.rs:161` (saturating bump), `rows.rs:153` and `crates/grid-core/src/table.rs:156` (`next_id += 1`), `table.rs:199` (`id.0 + 1`).
- **Tests:** `robustness.rs`, `the_largest_row_id_does_not_break_inserts` and `restoring_the_largest_row_id_on_a_table_does_not_panic`.

### QA-004: a checklist of many values tests every row once per value

- **Severity:** high. **Area:** filter performance.
- **Repro:** a text column of 200,000 rows with 20,000 distinct values; `ColumnFilter::new("s", Condition::InSet(<10,000 values>)).to_filter(..)` and `matching`. The column menu builds this from its checklist, which lists up to 10,000 values (`MAX_FACET_VALUES`); `NotInSet` builds the same set under a "not".
- **Expected:** one pass over the rows: look the values up in the dictionary once, then test each row's code (as `Compare::Eq` already does for one value).
- **Actual:** 2.8 s in a release build (500 ms budget); it grows with values times rows, so a million rows takes about 14 s. 2,000 values over 200,000 rows took 0.53 s.
- **Where:** `crates/grid-query/src/filter.rs:164`, `Filter::OneOf` calls `leaf` once per value, and each builds a bitmap over every row.
- **Test:** `crates/grid-query/tests/stress.rs`, `a_large_checklist_filters_within_budget`.

### QA-008: a date-time with a long offset overflows and panics

- **Severity:** high. **Area:** parsing of pasted and imported text (rule 1). Tracked as #36.
- **Repro:** `parse_value("2020-01-01T00:00+999999999999999999:00", &ColumnSpec::new("a", "A", ColumnType::DateTime))`; also `-1000000000000:00` and `+0:999999999999999999`. A paste or an import of such a field reaches it.
- **Expected:** a `ParseError`.
- **Actual:** "attempt to multiply with overflow" in debug; in release a wrong date-time.
- **Where:** `crates/grid-formats/src/text.rs:65` (`hours * 60`, and the shift times 60,000,000 after it).
- **Test:** `crates/grid-formats/tests/stress_io.rs`, `a_huge_time_zone_offset_is_refused`.

### QA-005: each group searches the whole list of open or closed groups

- **Severity:** medium. **Area:** grouping performance.
- **Repro:** 160,000 rows in 40,000 groups; `ViewQuery { group_by: [g], expanded: Expansion::Only(<all 40,000 paths>) }`; `execute`. A user who opens many groups one by one builds such a list in the view (`GridState::toggle_group`).
- **Expected:** time that grows with the groups, not their square.
- **Actual:** 1.9 s in release (500 ms budget); 5,000 groups took 71 ms.
- **Where:** `crates/grid-core/src/query.rs:143`, `Expansion::is_open` scans the list for every group emitted by `crates/grid-query/src/exec.rs`.
- **Test:** `stress.rs`, `many_open_groups_flatten_within_budget`.

### QA-007: two columns with the same ID are accepted

- **Severity:** medium. **Area:** schema.
- **Repro:** `Table::new(vec![ColumnSpec::new("a", "First", Int), ColumnSpec::new("a", "Second", Text)])`.
- **Expected:** refused, or the second renamed, since queries, edits, filters and selection name columns by ID.
- **Actual:** both kept; `column_index` finds only the first, so the second can be neither sorted, filtered nor edited by ID.
- **Where:** `crates/grid-core/src/table.rs:54` (`with_limits`), `table.rs:90` (`column_index`).
- **Test:** `robustness.rs`, `a_schema_with_a_repeated_column_id_is_refused_or_renamed`.

### QA-012: resizing one row turns a uniform axis into per-row state

- **Severity:** medium. **Area:** layout memory (rule 9).
- **Repro:** `let mut axis = Axis::uniform(10_000_000, 24.0); axis.set_size(5, 48.0);`
- **Expected:** a uniform axis with a few exceptions keeps memory flat.
- **Actual:** the axis becomes `Axis::Variable` with a size and a sum per row: about 120 MB for ten million rows (the table's row limit), and a pass over all of them, for one resize.
- **Where:** `crates/grid-layout/src/axis.rs:168`, `set_size`.
- **Test:** `crates/grid-layout/tests/stress_layout.rs`, `resizing_one_row_of_a_huge_axis_keeps_memory_flat`.

### QA-013: a closed not-a-number group cannot be opened again

- **Severity:** medium. **Area:** grouping in the view.
- **Repro:** a float column with not-a-number cells; `GridState::group_by([x])`; `toggle_group` on the not-a-number group (it closes); `toggle_group` on it again.
- **Expected:** the group opens again.
- **Actual:** it stays closed. Closing adds its path to `Expansion::AllExcept`; opening removes paths with `!=`, and not-a-number is not equal to itself, so the path is never removed. `Expansion::is_open` compares with `Value::same_path`, which treats not-a-numbers as one key.
- **Where:** `crates/grid-gpui/src/state.rs:277`, the `without` closure in `toggle_group`.
- **Test:** `crates/grid-gpui/tests/app_flow.rs`, `a_not_a_number_group_opens_again`.

### QA-014: a query naming an unknown column empties the grid and says nothing

- **Severity:** medium. **Area:** view state.
- **Repro:** `GridState::set_query(ViewQuery { sort: [SortKey { column: "missing", .. }], .. })` on a grid of 10 rows.
- **Expected:** a `GridEvent::Refused` and the rows kept, or the query refused.
- **Actual:** no event; the grid shows no rows, as if nothing matched.
- **Where:** `crates/grid-gpui/src/state.rs:135`, `result` turns any query error into an empty result.
- **Test:** `app_flow.rs`, `a_query_on_an_unknown_column_is_refused`.

### QA-006: columns past the column limit are dropped without an error

- **Severity:** low. **Area:** schema.
- **Repro:** `Table::new(<2,005 column specs>)`.
- **Expected:** an error, as rows past the row limit get.
- **Actual:** 2,000 columns kept, the rest silently gone; `import_delimited` does the same with a wide header.
- **Where:** `crates/grid-core/src/table.rs:55`; `crates/grid-formats/src/import.rs:39`.
- **Test:** `stress.rs`, `a_wide_table_sorts_filters_and_groups_on_its_last_column`, which records the current behavior.

### QA-009: offsets over a day and minutes past 59 are accepted

- **Severity:** low. **Area:** parsing. Part of #36.
- **Repro:** `parse_value("2020-01-01T00:00+99:99", <date-time spec>)`.
- **Expected:** a `ParseError`; offsets run from -14:00 to +14:00.
- **Actual:** `Ok`, shifted by 100 hours 39 minutes.
- **Where:** `crates/grid-formats/src/text.rs:62` to `66`.
- **Test:** `stress_io.rs`, `an_offset_out_of_range_is_refused`.

### QA-010: dates outside the years 0 to 9999 do not read back from plain export

- **Severity:** low. **Area:** export and the clipboard. Tracked as #46; decimals with a scale above 28 likewise (#59).
- **Repro:** `format_value(&Value::Date(-800_000), <date spec>)` gives `-221-09-04`; `parse_value` of it fails. Also `Date(i32::MAX)`, `DateTime(i64::MIN)` and `DateTime(i64::MAX)`.
- **Expected:** plain export reads back exactly (`ExportOptions::formatted` says so).
- **Actual:** `ParseError`; a copy and paste of such a cell is refused.
- **Where:** `crates/grid-formats/src/text.rs:135` (`date_text`) against `text.rs:31` (four-digit years only).
- **Test:** `stress_io.rs`, `every_date_and_date_time_reads_back_from_its_plain_form`.

### QA-011: a percent too large to scale is shown as a plain number

- **Severity:** low. **Area:** display.
- **Repro:** `display_value(&Value::Decimal(Decimal { mantissa: i128::MAX, scale: 0 }), <spec with Format::Percent>)`.
- **Expected:** a percent, or a mark that it does not fit.
- **Actual:** `170141183460469231731687303715884105727`: no percent sign and not multiplied by 100, so it reads as a value a hundred times smaller.
- **Where:** `crates/grid-formats/src/display.rs:109`; the fallback after it is `format_value`.
- **Test:** `stress_io.rs`, `a_percent_that_cannot_be_scaled_still_reads_as_a_percent`.

### QA-015: sum and average of choices, dates and booleans give numbers

- **Severity:** low. **Area:** aggregates.
- **Repro:** `aggregate(&table, <choice column>, AggregateFn::Sum, &rows)` over choices 2 and 1.
- **Expected:** null (or refused), as for text.
- **Actual:** `Float(3.0)`, the sum of the option indices. Dates give the sum of day counts; booleans count the trues.
- **Where:** `crates/grid-query/src/aggregate.rs:102`; the integer path takes every type stored as an integer.
- **Test:** `crates/grid-query/tests/qa_semantics.rs`, `sums_of_what_is_not_a_quantity_are_null`.

### QA-016: integers are compared with floats in floating point

- **Severity:** low. **Area:** filter semantics (rule 6: integers are exact). What remains of #52, which fixed decimals and integers.
- **Repro:** an integer column holding 2^53 + 1; `Filter::Is { compare: Eq, value: Value::Float(2^53) }`.
- **Expected:** no match.
- **Actual:** one match: the cell is turned into a float and rounds to 2^53.
- **Where:** `crates/grid-query/src/filter.rs:84`.
- **Test:** `qa_semantics.rs`, `an_integer_compares_with_a_float_exactly`.

### QA-017: text order tests fold every row's text

- **Severity:** low. **Area:** filter performance (rule 7).
- **Repro:** 200,000 text rows of 1,000 distinct values; `Filter::Is { compare: Lt, value: "word 5" }`.
- **Expected:** about as fast as `Eq`, by comparing against the dictionary's ranks once.
- **Actual:** 32 ms against 0.27 ms for `Eq` in release; each row's text is folded and compared. No column menu builds this test today, but the view query allows it.
- **Where:** `crates/grid-query/src/filter.rs:117`, the general branch of `leaf`.
- **Test:** `qa_semantics.rs`, `a_text_order_test_is_as_fast_as_an_equality_test`.

### QA-018: a text test on a choice column matches nothing

- **Severity:** low. **Area:** filter semantics.
- **Repro:** a choice column with options `low`, `mid`, `high`; `Filter::Is { compare: Contains, value: "hig" }`.
- **Expected:** the rows whose label holds the text, as search and find match.
- **Actual:** no row. The menus do not offer "contains" for choices, so only a host's query meets it.
- **Where:** `crates/grid-query/src/filter.rs:117`; the general branch refuses every text test.
- **Test:** `qa_semantics.rs`, `contains_on_a_choice_column_tests_its_labels`.

### QA-019: counting a range over every position overflows

- **Severity:** low. **Area:** selection.
- **Repro:** `CellRange { anchor: Cell::default(), head: Cell { row: usize::MAX, column: 3 } }.cell_count()`.
- **Expected:** a saturated count.
- **Actual:** "attempt to add with overflow" in debug; `bottom - top + 1` is not saturated, though the product after it is.
- **Where:** `crates/grid-interact/src/selection.rs:48`.
- **Test:** `crates/grid-interact/tests/sequences.rs`, `a_range_over_every_position_counts_without_overflow`.

### QA-020: fields past the header and blank lines are dropped silently on import

- **Severity:** low. **Area:** import.
- **Repro:** `import_delimited("a,b\n1,2,3,4\n", ',', ..)` keeps two columns and drops `3,4`; `import_delimited("a\n1\n\n2\n", ..)` gives two rows, not three with an empty one between.
- **Expected:** a column for every field, or a notice of what was left out; a blank line in a one-column file is a row with an empty cell.
- **Actual:** dropped without a word. #37 covers the round trip of a row with one empty field.
- **Where:** `crates/grid-formats/src/import.rs:39`; `crates/grid-formats/src/delimited.rs:36`.

### QA-021: type inference turns long integers into floats and a few words into numbers

- **Severity:** low. **Area:** import.
- **Repro:** a column of `9223372036854775808` and `1` imports as a float column, and the first value becomes `9.223372036854776e18`; a column of `nan`, `inf`, `Infinity` imports as floats.
- **Expected:** exact numbers stay exact (a decimal column, or text); words stay text.
- **Actual:** digits lost, and words read as numbers.
- **Where:** `crates/grid-formats/src/import.rs:10`, `infer_type` tries `Float` straight after `Int`, and Rust's float parser accepts `nan` and `inf`.

## Passes with no new finding

- **Sorting:** every common type (integer with its extremes, float with not-a-number, infinities and negative zero, text with case and accents, boolean, date, decimal, choice, date-time, duration) sorted both ways on the radix path over 30,000 rows, and random three-key sorts under a filter and a search, are total and follow the shared semantics pair by pair (`stress.rs`).
- **Edit histories:** seeded histories of thousands of steps (cell edits, inserts before rows, deletes, moves, refused batches, undo and redo, queries between) leave the table exactly in a state it went through, row order included, with no row ID reused; a 50,000-row delete and a 100,000-cell fill undo in one step (`sequences.rs`). This confirms #51 is fixed on `main`.
- **Filters:** a filter at the depth limit is taken and one past it refused; 100,000 nested levels are refused without recursing; 2,000 tests under one "any" stay within budget.
- **Scale:** the pipeline (no query, text sort, two-key sort, search, two-level grouping with three aggregates, facet and find) runs at 200,000 rows in a debug build within budget, and at two million rows in release (ignored by default as heavy). A table at the 2,000-column limit sorts, filters and groups on its last column. Grouping by 1,000 columns does not overflow the stack.
- **Layout:** 2^40 rows lay out, hit test and reveal the last row exactly; scroll scaling maps back and forth; 100,000 resizes keep offsets equal to the sum of sizes (`stress_layout.rs`).
- **Import, paste and export:** 60,000 rows with quoted delimiters, quotes and line breaks import with the right types, export and read back equal; hostile text (a million quotes, a quote left open over 2 MB, 200,000 delimiters, half a million line breaks) is read without panic; 100,000 pasted lines become edits and new rows, and one bad field refuses the paste; every parser takes hostile text and gives values its type accepts; an export stops at the row limit (`stress_io.rs`).
- **End to end:** an imported file sorted, edited (the selection follows its row), undone, filtered by checklist and search, grouped and toggled, copied, pasted into new rows, rows inserted and deleted, undone, and exported back to the same data; 120 rapid random steps on 100,000 rows keep the counts right and the selection on its row; 120,000 rows selected, copied, refused for delete, pasted over themselves and undone (`app_flow.rs`).
