# QA findings

A review and QA pass over `main` as of 8 December 2026 (1.0.0): stress tests at large row and column counts, long seeded sequences of edits and undo, deep and wide filters, large and hostile imports and pastes, layout at a trillion rows, and the grid driven end to end as an app would drive it.

Every QA- finding but QA-004, QA-005, QA-006, QA-017, QA-020 and QA-021 has a test that shows it, marked `#[ignore]` with the finding's ID so CI stays green; run one with `cargo test -p <crate> --test <file> -- --ignored`. QA-004, QA-005 and QA-017 are costs, not wrong answers: tests do not read the clock, so they are measured with `cargo run --release -p grid-query --example costs`. Where an open issue already tracks the same defect, it is named. The UI- findings come from the frames of the end-to-end run and have a video instead of a test.

QA-001, QA-002, QA-003, QA-004, QA-005, QA-006, QA-007, QA-008, QA-009, QA-010, QA-011, QA-012, QA-013, QA-014, QA-015, QA-016, QA-017, QA-018, QA-019, QA-020 and QA-021 are fixed: their tests are no longer ignored and run in CI. QA-006, QA-020 and QA-021 have tests of their own: `the_checked_constructors_refuse_columns_past_the_limit` in `crates/grid-core/tests/table.rs`, and `fields_past_the_header_get_columns_of_their_own`, `a_blank_line_in_one_column_is_an_empty_row` and `long_integers_stay_exact_and_words_stay_text` in `crates/grid-formats/tests/import_with.rs`. QA-004 is also checked by `crates/grid-query/tests/checklist.rs`, QA-005 by `crates/grid-core/tests/groups.rs`, and QA-017 by a unit test in `crates/grid-query/src/text_order.rs`; the last two count the work done.

Every UI- finding is fixed. UI-1, UI-2 and UI-3 have tests in a headless window: `crates/grid-gpui/tests/bars.rs` (`the_status_bar_groups_large_counts`, `the_search_and_find_bars_cover_no_cell`) and `crates/grid-gpui/tests/columns.rs` (`the_menu_stays_inside_a_short_window`); UI-4 has `imported_amounts_show_the_places_they_were_written_with` in `crates/grid-formats/tests/delimited_edges.rs`. The end-to-end run checks UI-2 in its `search` scenario and UI-4 in its `demo` scenario.

## Summary

| Severity | Count |
|---|---|
| Critical | 0 |
| High | 5 |
| Medium | 6 |
| Low | 14 |
| **Total** | **25** |

| ID | Severity | Area | Title | Status |
|---|---|---|---|---|
| QA-001 | High | Source contract | A page range whose start is past its end panics | Fixed |
| QA-002 | High | Source contract | A page after a row with a limit near `usize::MAX` panics | Fixed |
| QA-003 | High | Row IDs | Restoring the largest row ID panics, or in release duplicates IDs (#34, #35) | Fixed |
| QA-004 | High | Filter performance | A checklist of many values tests every row once per value | Fixed |
| QA-008 | High | Parsing | A date-time with a long offset overflows and panics (#36) | Fixed |
| QA-005 | Medium | Grouping performance | Each group searches the whole list of open or closed groups | Fixed |
| QA-007 | Medium | Schema | Two columns with the same ID are accepted | Fixed |
| QA-012 | Medium | Layout memory | Resizing one row turns a uniform axis into per-row state | Fixed |
| QA-013 | Medium | Grouping in the view | A closed not-a-number group cannot be opened again | Fixed |
| QA-014 | Medium | View state | A query naming an unknown column empties the grid and says nothing | Fixed |
| UI-3 | Medium | Context menu | The context menu runs past the bottom of a short window | Fixed |
| QA-006 | Low | Schema | Columns past the column limit are dropped without an error | Fixed |
| QA-009 | Low | Parsing | Offsets over a day and minutes past 59 are accepted (#36) | Fixed |
| QA-010 | Low | Export | Dates outside the years 0 to 9999 do not read back from plain export (#46) | Fixed |
| QA-011 | Low | Display | A percent too large to scale is shown as a plain number | Fixed |
| QA-015 | Low | Aggregates | Sum and average of choices, dates and booleans give numbers | Fixed |
| QA-016 | Low | Filter semantics | Integers are compared with floats in floating point | Fixed |
| QA-017 | Low | Filter performance | Text order tests fold every row's text | Fixed |
| QA-018 | Low | Filter semantics | A text test on a choice column matches nothing | Fixed |
| QA-019 | Low | Selection | Counting a range over every position overflows | Fixed |
| QA-020 | Low | Import | Fields past the header and blank lines are dropped silently | Fixed |
| QA-021 | Low | Import | Type inference: integers past 64 bits become floats; "nan" and "inf" make a column numeric | Fixed |
| UI-1 | Low | Status bar | Row counts in the status bar are not grouped | Fixed |
| UI-2 | Low | Search bar | The search bar covers the first row's last cells | Fixed |
| UI-4 | Low | Import | Imported amounts lose the decimals they were written with | Fixed |

## Findings

One file per severity, so that no file outgrows the size limit:

- [High](docs/qa/high.md): QA-001 to QA-004 and QA-008.
- [Medium](docs/qa/medium.md): QA-005, QA-007, QA-012, QA-013 and QA-014.
- [Low](docs/qa/low.md): QA-006, QA-009 to QA-011 and QA-015 to QA-021.
- [The end-to-end run](docs/qa/e2e.md): UI-1 to UI-4, seen in the frames of `cargo run -p grid-gpui --example e2e` (`qa/ci/README.md`), with videos.

What was checked and found sound is in [docs/qa/passes.md](docs/qa/passes.md).
