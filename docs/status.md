# Status

Newest first.

## 2026-12-09: import, limit and date edges (QA-006, QA-010, QA-011, QA-019 to QA-021)

Six low QA findings fixed.

- **Column limit** (QA-006). `Table::try_new` and `Table::try_with_limits` refuse a schema past the column limit with `SourceError::Limit("columns")`. `import_delimited` refuses text wider than the limit the same way, and `import_delimited_with` with no columns given refuses it with `ImportError::TooManyColumns`. `Table::new` and `Table::with_limits` keep their signatures and still keep the first so many columns, so no caller changes. The stress test that recorded the old cut now checks the refusal.
- **Dates outside 0 to 9999** (QA-010, #46). The plain form of a year outside 0 to 9999 has a sign and at least four digits (`-0221-09-04`, `+10000-01-01`), and the parser reads it, so every `Date` and `DateTime` value, `i32::MIN` to `i32::MAX` days and `i64::MIN` to `i64::MAX` microseconds, reads back exactly. Unsigned years still have exactly four digits. `micros_from_datetime` computes in 128 bits and gives `None` where it overflowed. `days_from_date` keeps its -9999 to 9999 bound. Decimals with a scale above 28 (#59) are left open.
- **Percent** (QA-011). A decimal, integer or float whose percentage does not fit the arithmetic shows its digits with the point moved two places and the percent sign, exactly, instead of the plain number.
- **Range count** (QA-019). `CellRange::cell_count` saturates on both sides.
- **Import shape** (QA-020). Fields past the header get columns titled by their position (`Column 3`); a blank line in text one column wide is a row with an empty cell, and is skipped in wider text; blank lines before the header line are not rows. `import_delimited_with` finds a position on any line, so `NoField` means no line has the field, as it says. `read_delimited` is unchanged and still skips blank lines (#37 stays open for it).
- **Inference** (QA-021). A column holding an integer too long for 64 bits is a decimal when every field is a plain number, else text; a float field must write a digit, so `nan`, `inf` and `Infinity` are text. A declared float column still reads them.
- **Tests.** The ignored tests for QA-010, QA-011 and QA-019 run; new: `the_checked_constructors_refuse_columns_past_the_limit` (grid-core), `years_outside_four_digits_are_written_with_a_sign` (dates), `fields_past_the_header_get_columns_of_their_own`, `a_blank_line_in_one_column_is_an_empty_row` and `long_integers_stay_exact_and_words_stay_text` (import). Tests that recorded the old behaviour (inference cases, the import cut, the percent fallback) state the new one.
- **Code and specification.** `docs/spec/data.md` B21 has the plain date form, the imported shape and the percent rule, and the inference rule for long integers and words; `docs/spec/integration.md` says where a position is found.
- Pipeline: no query stage changed, so no new numbers.

## 2026-12-09: exact integers against floats, text order by rank, choices by label, sums of numbers only

Four low findings in `grid-query`, all fixed; their tests are no longer ignored.

- **Sums and averages** (QA-015). Of a choice, date, date-time or yes-or-no column they added up option positions, day counts and ticks; they are now null, as for text. Sum and average are of numbers only: integers, floats, decimals and durations. Tests: `sums_of_what_is_not_a_quantity_are_null` and `sums_of_numbers_stay_numbers` in `crates/grid-query/tests/qa_semantics.rs`.
- **Integers against floats** (QA-016). A filter on an integer column against a float turned each cell into a float, so 2^53 + 1 equalled 2^53; a float column against an integer did the same the other way. Both now compare exactly through `grid_core::compare_whole_float`, which `grid_core::compare` uses too; not-a-number stays above every number and the infinities beyond every integer. Tests: `an_integer_compares_with_a_float_exactly` and `integers_and_floats_order_exactly_both_ways` (both directions, `i64::MAX` against 2^63, fractions, not-a-number, infinities).
- **Text order tests** (QA-017). "Less than" and the rest on a text column folded and compared every row's text. The wanted text is now placed among the dictionary's ranks once, by its own rank when the column holds it or by a binary search otherwise, and each row is decided by its code. A unit test, `an_order_test_folds_a_few_strings_not_every_row` in `crates/grid-query/src/text_order.rs`, counts the strings folded: at most 11 for 1,000 distinct strings over 20,000 rows, and none for a string the column holds. `text_order_tests_agree_with_the_shared_order_for_any_text` checks the answers against `grid_core::compare` for strings in and out of the column.
- **Text tests on choices** (QA-018). "Contains" and "starts with" on a choice column matched nothing; they now test the option labels, folding case and accents as search does. Tests: `contains_on_a_choice_column_tests_its_labels` and `text_tests_on_choices_fold_case_and_accents`.
- **Code and specification.** `docs/spec/data.md` B21 did not say what sums of non-numbers give, how integers meet floats, or what a text test on choices does; the spec is updated to the new behavior in its Numbers, Text search and Aggregates rows.
- **Pipeline** (release, `cargo run --release -p grid-query --example costs`): text `Lt` over 200,000 rows of 1,000 strings 33.7 ms before, 0.40 ms after; `Eq` 0.29 ms and 0.30 ms. `--example bench` is unchanged within noise (numeric filter 2.24 and 2.27 ms, text contains 25.3 and 25.4 ms, group with sum and average 51.6 and 53.1 ms).
- Not done: a text test on a multi-choice column still matches nothing, as search does there.

Earlier entries: [`status-2026-12-08-4.md`](status-2026-12-08-4.md), [`status-2026-12-08-3.md`](status-2026-12-08-3.md), [`status-2026-12-08-2.md`](status-2026-12-08-2.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-06.md`](status-2026-12-06.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-25.md`](status-2026-11-25.md).
