# QA findings: medium severity

Part of the findings log; the summary and the IDs are in [`QA_FINDINGS.md`](../../QA_FINDINGS.md).

### QA-005: each group searches the whole list of open or closed groups

- **Severity:** medium. **Area:** grouping performance.
- **Repro:** 160,000 rows in 40,000 groups; `ViewQuery { group_by: [g], expanded: Expansion::Only(<all 40,000 paths>) }`; `execute`. A user who opens many groups one by one builds such a list in the view (`GridState::toggle_group`).
- **Expected:** time that grows with the groups, not their square.
- **Actual:** 1.9 s in release; 5,000 groups took 71 ms.
- **Where:** `crates/grid-core/src/query.rs:143`, `Expansion::is_open` scans the list for every group emitted by `crates/grid-query/src/exec.rs`.
- **Measure:** `cargo run --release -p grid-query --example costs`. Tests do not read the clock, and the work done cannot be counted from outside the grouping, so the fix should come with a check on work done.
- **Fixed:** `execute` indexes the expansion's paths once in `OpenGroups`, hashed so that every not-a-number and both zeros hash alike, as `Value::same_path` matches them; each group is compared only with the paths sharing its hash. `OpenGroups::compared` counts the comparisons, and `crates/grid-core/tests/groups.rs` checks 80,000 lookups among 40,000 paths make at most 80,000, and that every answer is that of `Expansion::is_open`. The repro now takes 26 ms in release.

### QA-007: two columns with the same ID are accepted

- **Severity:** medium. **Area:** schema.
- **Repro:** `Table::new(vec![ColumnSpec::new("a", "First", Int), ColumnSpec::new("a", "Second", Text)])`.
- **Expected:** refused, or the second renamed, since queries, edits, filters and selection name columns by ID.
- **Actual:** both kept; `column_index` finds only the first, so the second can be neither sorted, filtered nor edited by ID.
- **Where:** `crates/grid-core/src/table.rs:54` (`with_limits`), `table.rs:90` (`column_index`).
- **Test:** `robustness.rs`, `a_schema_with_a_repeated_column_id_is_refused_or_renamed`.
- **Fixed:** a repeated ID is renamed to the first free one of `a 2`, `a 3` and so on, missing every ID as declared; the renamed column can be sorted, filtered and edited by its new ID.

### QA-012: resizing one row turns a uniform axis into per-row state

- **Severity:** medium. **Area:** layout memory (rule 9).
- **Repro:** `let mut axis = Axis::uniform(10_000_000, 24.0); axis.set_size(5, 48.0);`
- **Expected:** a uniform axis with a few exceptions keeps memory flat.
- **Actual:** the axis becomes `Axis::Variable` with a size and a sum per row: about 120 MB for ten million rows (the table's row limit), and a pass over all of them, for one resize.
- **Where:** `crates/grid-layout/src/axis.rs:168`, `set_size`.
- **Test:** `crates/grid-layout/tests/stress_layout.rs`, `resizing_one_row_of_a_huge_axis_keeps_memory_flat`.
- **Fixed:** `Axis::Uniform` keeps resized items as exceptions (`Resized`), in sorted chunks of at most 512 with running sums per chunk; offsets and hit tests are binary searches over them, and a resize writes one chunk and the chunk sums, so resizing a million rows one by one stays a few hundred entries a resize. The axis becomes variable once more than an eighth of its items are resized. `crates/grid-layout/tests/resized.rs` checks every answer against a variable axis of the same sizes.

### QA-013: a closed not-a-number group cannot be opened again

- **Severity:** medium. **Area:** grouping in the view.
- **Repro:** a float column with not-a-number cells; `GridState::group_by([x])`; `toggle_group` on the not-a-number group (it closes); `toggle_group` on it again.
- **Expected:** the group opens again.
- **Actual:** it stays closed. Closing adds its path to `Expansion::AllExcept`; opening removes paths with `!=`, and not-a-number is not equal to itself, so the path is never removed. `Expansion::is_open` compares with `Value::same_path`, which treats not-a-numbers as one key.
- **Where:** `crates/grid-gpui/src/state.rs:277`, the `without` closure in `toggle_group`.
- **Test:** `crates/grid-gpui/tests/app_flow.rs`, `a_not_a_number_group_opens_again`.
- **Fixed:** opening a group removes its path with `Value::same_path`, the comparison grouping uses, so a not-a-number group opens again.

### QA-014: a query naming an unknown column empties the grid and says nothing

- **Severity:** medium. **Area:** view state.
- **Repro:** `GridState::set_query(ViewQuery { sort: [SortKey { column: "missing", .. }], .. })` on a grid of 10 rows.
- **Expected:** a `GridEvent::Refused` and the rows kept, or the query refused.
- **Actual:** no event; the grid shows no rows, as if nothing matched.
- **Where:** `crates/grid-gpui/src/state.rs:135`, `result` turns any query error into an empty result.
- **Test:** `app_flow.rs`, `a_query_on_an_unknown_column_is_refused`.
- **Fixed:** `set_query` and `group_by` run the query first; one the data cannot answer is refused with `GridEvent::Refused`, and the view keeps its query and rows, as filters already did. Also tested by `grouping_by_an_unknown_column_is_refused`.
