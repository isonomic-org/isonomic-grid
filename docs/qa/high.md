# QA findings: high severity

Part of the findings log; the summary and the IDs are in [`QA_FINDINGS.md`](../../QA_FINDINGS.md).

### QA-001: a page range whose start is past its end panics

- **Severity:** high. **Area:** source contract (`DataSource::fetch` on `MemorySource`).
- **Repro:** a `MemorySource` with 10 rows; `fetch(&FetchRequest { query: ViewQuery::default(), group_path: vec![], page: PageRequest::Range(5..2) })`.
- **Expected:** an empty page, or an error value (rule 1).
- **Actual:** panics with "slice index starts at 5 but ends at 2", in debug and release builds.
- **Where:** `crates/grid-query/src/memory.rs:144` clamps both ends to the length but not the start to the end; `memory.rs:158` slices.
- **Test:** `crates/grid-query/tests/robustness.rs`, `a_reversed_range_is_empty`.
- **Status:** fixed. A reversed range is an empty page; the test runs in CI.

### QA-002: a page after a row with a limit near usize::MAX panics

- **Severity:** high. **Area:** source contract.
- **Repro:** `fetch` with `PageRequest::After { row: <first row's ID>, limit: usize::MAX }`.
- **Expected:** the rows after it, to the end.
- **Actual:** "attempt to add with overflow" in debug; in release the sum wraps, the range ends before it starts and the slice panics.
- **Where:** `crates/grid-query/src/memory.rs:147`, `start + limit`; `saturating_add` would do.
- **Test:** `robustness.rs`, `an_unbounded_page_after_a_row_runs_to_the_end`.
- **Status:** fixed. The page end saturates and runs to the last row; the test runs in CI.

### QA-003: restoring the largest row ID panics, or in release duplicates IDs

- **Severity:** high. **Area:** row IDs (rules 1 and 2). Tracked as #34 and #35; still present after the M3 batch path.
- **Repro:** `source.apply(&[Edit::RestoreRow { row: RowId(u64::MAX), values: vec![], before: None }])`, then `source.apply(&[Edit::insert(vec![]), Edit::insert(vec![])])`. Or `Table::restore(RowId(u64::MAX), &[])` then `push`.
- **Expected:** IDs stay unique and nothing panics; a restore of an ID that was never handed out may be refused.
- **Actual:** debug: overflow panic in `push`. Release: the batch path saturates `next_id` at `u64::MAX`, the next insert takes `RowId(u64::MAX)` again, and the table holds two rows with one ID (5 unique IDs among 6 rows in the test). A change received from another party can carry such an ID.
- **Where:** `crates/grid-core/src/rows.rs:161` (saturating bump), `rows.rs:153` and `crates/grid-core/src/table.rs:156` (`next_id += 1`), `table.rs:199` (`id.0 + 1`).
- **Tests:** `robustness.rs`, `the_largest_row_id_does_not_break_inserts` and `restoring_the_largest_row_id_on_a_table_does_not_panic`.
- **Status:** fixed. Row IDs run from 1 to `u64::MAX - 1`; restoring `RowId(u64::MAX)` and inserting once IDs run out are refused with `SourceError::Limit("row IDs")`. Both tests run in CI.

### QA-004: a checklist of many values tests every row once per value

- **Severity:** high. **Area:** filter performance.
- **Repro:** a text column of 200,000 rows with 20,000 distinct values; `ColumnFilter::new("s", Condition::InSet(<10,000 values>)).to_filter(..)` and `matching`. The column menu builds this from its checklist, which lists up to 10,000 values (`MAX_FACET_VALUES`); `NotInSet` builds the same set under a "not".
- **Expected:** one pass over the rows: look the values up in the dictionary once, then test each row's code (as `Compare::Eq` already does for one value).
- **Actual:** 2.8 s in a release build; it grows with values times rows, so a million rows takes about 14 s. 2,000 values over 200,000 rows took 0.53 s.
- **Where:** `crates/grid-query/src/filter.rs:164`, `Filter::OneOf` calls `leaf` once per value, and each builds a bitmap over every row.
- **Measure:** `cargo run --release -p grid-query --example costs`. Tests do not read the clock, and the work done cannot be counted from outside the filter, so the fix should come with a check on work done.
- **Status:** fixed. `Filter::OneOf` looks its values up once and tests each row once. `crates/grid-query/tests/checklist.rs` checks that it keeps what one equality per value keeps, and the bench has two checklist cases.

### QA-008: a date-time with a long offset overflows and panics

- **Severity:** high. **Area:** parsing of pasted and imported text (rule 1). Tracked as #36.
- **Repro:** `parse_value("2020-01-01T00:00+999999999999999999:00", &ColumnSpec::new("a", "A", ColumnType::DateTime))`; also `-1000000000000:00` and `+0:999999999999999999`. A paste or an import of such a field reaches it.
- **Expected:** a `ParseError`.
- **Actual:** "attempt to multiply with overflow" in debug; in release a wrong date-time.
- **Where:** `crates/grid-formats/src/text.rs:65` (`hours * 60`, and the shift times 60,000,000 after it).
- **Test:** `crates/grid-formats/tests/stress_io.rs`, `a_huge_time_zone_offset_is_refused`.
- **Status:** fixed. An offset is one or two digits of hours and of minutes; longer offsets are a parse error. The test runs in CI.
