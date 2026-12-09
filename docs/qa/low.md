# QA findings: low severity

Part of the findings log; the summary and the IDs are in [`QA_FINDINGS.md`](../../QA_FINDINGS.md).

### QA-006: columns past the column limit are dropped without an error

- **Severity:** low. **Area:** schema.
- **Repro:** `Table::new(<2,005 column specs>)`.
- **Expected:** an error, as rows past the row limit get.
- **Actual:** 2,000 columns kept, the rest silently gone; `import_delimited` does the same with a wide header.
- **Where:** `crates/grid-core/src/table.rs:55`; `crates/grid-formats/src/import.rs:39`.
- **Test:** `stress.rs`, `a_wide_table_sorts_filters_and_groups_on_its_last_column`, which records the current behavior.
- **Status:** fixed. `Table::try_new` and `Table::try_with_limits` refuse a schema past the limit with `SourceError::Limit("columns")`; `import_delimited` refuses text wider than the limit the same way, and `import_delimited_with` with no columns given refuses it with `ImportError::TooManyColumns`. `Table::new` and `Table::with_limits` still keep the first so many columns, as documented, so existing callers build unchanged. Tests: the stress test above, now checking the refusal, and `the_checked_constructors_refuse_columns_past_the_limit` in `crates/grid-core/tests/table.rs`.

### QA-009: offsets over a day and minutes past 59 are accepted

- **Severity:** low. **Area:** parsing. Part of #36.
- **Repro:** `parse_value("2020-01-01T00:00+99:99", <date-time spec>)`.
- **Expected:** a `ParseError`; offsets run from -14:00 to +14:00.
- **Actual:** `Ok`, shifted by 100 hours 39 minutes.
- **Where:** `crates/grid-formats/src/text.rs:62` to `66`.
- **Test:** `stress_io.rs`, `an_offset_out_of_range_is_refused`.
- **Status:** fixed. Minutes must be below 60 and the offset at most 18:00 either way; the test runs in CI.

### QA-010: dates outside the years 0 to 9999 do not read back from plain export

- **Severity:** low. **Area:** export and the clipboard. Tracked as #46; decimals with a scale above 28 likewise (#59).
- **Repro:** `format_value(&Value::Date(-800_000), <date spec>)` gives `-221-09-04`; `parse_value` of it fails. Also `Date(i32::MAX)`, `DateTime(i64::MIN)` and `DateTime(i64::MAX)`.
- **Expected:** plain export reads back exactly (`ExportOptions::formatted` says so).
- **Actual:** `ParseError`; a copy and paste of such a cell is refused.
- **Where:** `crates/grid-formats/src/text.rs:135` (`date_text`) against `text.rs:31` (four-digit years only).
- **Test:** `stress_io.rs`, `every_date_and_date_time_reads_back_from_its_plain_form`.
- **Status:** fixed for dates and date-times. A year outside 0 to 9999 is written with a sign and at least four digits (`-0221-09-04`, `+10000-01-01`) and reads back; `micros_from_datetime` no longer overflows at the ends of the range. The test runs in CI, with `years_outside_four_digits_are_written_with_a_sign` in `crates/grid-formats/tests/dates.rs`. Decimals with a scale above 28 (#59) are left open.

### QA-011: a percent too large to scale is shown as a plain number

- **Severity:** low. **Area:** display.
- **Repro:** `display_value(&Value::Decimal(Decimal { mantissa: i128::MAX, scale: 0 }), <spec with Format::Percent>)`.
- **Expected:** a percent, or a mark that it does not fit.
- **Actual:** `170141183460469231731687303715884105727`: no percent sign and not multiplied by 100, so it reads as a value a hundred times smaller.
- **Where:** `crates/grid-formats/src/display.rs:109`; the fallback after it is `format_value`.
- **Test:** `stress_io.rs`, `a_percent_that_cannot_be_scaled_still_reads_as_a_percent`.
- **Status:** fixed. A number whose percentage does not fit in the arithmetic shows its digits with the point moved two places and the percent sign, exactly; the test runs in CI.

### QA-015: sum and average of choices, dates and booleans give numbers

- **Severity:** low. **Area:** aggregates.
- **Repro:** `aggregate(&table, <choice column>, AggregateFn::Sum, &rows)` over choices 2 and 1.
- **Expected:** null (or refused), as for text.
- **Actual:** `Float(3.0)`, the sum of the option indices. Dates give the sum of day counts; booleans count the trues.
- **Where:** `crates/grid-query/src/aggregate.rs:102`; the integer path takes every type stored as an integer.
- **Test:** `crates/grid-query/tests/qa_semantics.rs`, `sums_of_what_is_not_a_quantity_are_null`.
- **Status:** fixed. Sum and average are of numbers only (integers, floats, decimals and durations) and null for every other type; `docs/spec/semantics.md` B21 now says so. The test runs in CI, with `sums_of_numbers_stay_numbers` beside it.

### QA-016: integers are compared with floats in floating point

- **Severity:** low. **Area:** filter semantics (rule 6: integers are exact). What remains of #52, which fixed decimals and integers.
- **Repro:** an integer column holding 2^53 + 1; `Filter::Is { compare: Eq, value: Value::Float(2^53) }`.
- **Expected:** no match.
- **Actual:** one match: the cell is turned into a float and rounds to 2^53.
- **Where:** `crates/grid-query/src/filter.rs:84`.
- **Test:** `qa_semantics.rs`, `an_integer_compares_with_a_float_exactly`.
- **Status:** fixed. A whole number and a float are compared exactly (`grid_core::compare_whole_float`), in filters on integer and float columns both ways and in `grid_core::compare`; not-a-number stays above every number. The test runs in CI, with `integers_and_floats_order_exactly_both_ways`.

### QA-017: text order tests fold every row's text

- **Severity:** low. **Area:** filter performance (rule 7).
- **Repro:** 200,000 text rows of 1,000 distinct values; `Filter::Is { compare: Lt, value: "word 5" }`.
- **Expected:** about as fast as `Eq`, by comparing against the dictionary's ranks once.
- **Actual:** 32 ms against 0.27 ms for `Eq` in release; each row's text is folded and compared. No column menu builds this test today, but the view query allows it.
- **Where:** `crates/grid-query/src/filter.rs:117`, the general branch of `leaf`.
- **Measure:** `cargo run --release -p grid-query --example costs`. Tests do not read the clock, and the work done cannot be counted from outside the filter, so the fix should come with a check on work done.
- **Status:** fixed. The wanted text is placed among the dictionary's ranks once (by its own rank when the column holds it, else by a binary search), and rows are decided by rank: `Lt` takes 0.40 ms against 0.30 ms for `Eq` (33.7 ms before). The unit test `an_order_test_folds_a_few_strings_not_every_row` in `crates/grid-query/src/text_order.rs` counts the strings folded (at most 11 for 1,000 distinct over 20,000 rows; none for a string the column holds), and `text_order_tests_agree_with_the_shared_order_for_any_text` in `qa_semantics.rs` checks the answers.

### QA-018: a text test on a choice column matches nothing

- **Severity:** low. **Area:** filter semantics.
- **Repro:** a choice column with options `low`, `mid`, `high`; `Filter::Is { compare: Contains, value: "hig" }`.
- **Expected:** the rows whose label holds the text, as search and find match.
- **Actual:** no row. The menus do not offer "contains" for choices, so only a host's query meets it.
- **Where:** `crates/grid-query/src/filter.rs:117`; the general branch refuses every text test.
- **Test:** `qa_semantics.rs`, `contains_on_a_choice_column_tests_its_labels`.
- **Status:** fixed. "Contains" and "starts with" on a choice column test the option labels, folding case and accents as search does. The test runs in CI, with `text_tests_on_choices_fold_case_and_accents`.

### QA-019: counting a range over every position overflows

- **Severity:** low. **Area:** selection.
- **Repro:** `CellRange { anchor: Cell::default(), head: Cell { row: usize::MAX, column: 3 } }.cell_count()`.
- **Expected:** a saturated count.
- **Actual:** "attempt to add with overflow" in debug; `bottom - top + 1` is not saturated, though the product after it is.
- **Where:** `crates/grid-interact/src/selection.rs:48`.
- **Test:** `crates/grid-interact/tests/sequences.rs`, `a_range_over_every_position_counts_without_overflow`.
- **Status:** fixed. Both sides of the count saturate; the test runs in CI.

### QA-020: fields past the header and blank lines are dropped silently on import

- **Severity:** low. **Area:** import.
- **Repro:** `import_delimited("a,b\n1,2,3,4\n", ',', ..)` keeps two columns and drops `3,4`; `import_delimited("a\n1\n\n2\n", ..)` gives two rows, not three with an empty one between.
- **Expected:** a column for every field, or a notice of what was left out; a blank line in a one-column file is a row with an empty cell.
- **Actual:** dropped without a word. #37 covers the round trip of a row with one empty field.
- **Where:** `crates/grid-formats/src/import.rs:39`; `crates/grid-formats/src/delimited.rs:36`.
- **Status:** fixed. Import makes a column for every field of the widest line; one past the header is titled by its position (`Column 3`). A blank line in text one column wide is a row with an empty cell; in wider text it is skipped. `import_delimited_with` finds a position on any line, not only the header line. Tests: `fields_past_the_header_get_columns_of_their_own` and `a_blank_line_in_one_column_is_an_empty_row` in `crates/grid-formats/tests/import_with.rs`. `read_delimited` still skips blank lines, so #37 stays open for it.

### QA-021: type inference turns long integers into floats and a few words into numbers

- **Severity:** low. **Area:** import.
- **Repro:** a column of `9223372036854775808` and `1` imports as a float column, and the first value becomes `9.223372036854776e18`; a column of `nan`, `inf`, `Infinity` imports as floats.
- **Expected:** exact numbers stay exact (a decimal column, or text); words stay text.
- **Actual:** digits lost, and words read as numbers.
- **Where:** `crates/grid-formats/src/import.rs:10`, `infer_type` tries `Float` straight after `Int`, and Rust's float parser accepts `nan` and `inf`.
- **Status:** fixed. A column with an integer too long for 64 bits is a decimal when every field is a number in plain notation, else text; a float field must write a digit, so `nan`, `inf` and `Infinity` stay text. A declared float column still reads them. Tests: `inference_picks_the_narrowest_type` in `crates/grid-formats/tests/delimited_edges.rs` and `long_integers_stay_exact_and_words_stay_text` in `crates/grid-formats/tests/import_with.rs`.
