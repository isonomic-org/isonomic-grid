# Sort

Prefix `SORT`. QA plan: [sort-qa.md](sort-qa.md). Specification: B4 (dictionary and collation), B6 (the view query and pipeline), B9 (interaction), B16 (budgets), B21 (shared semantics), rules 6 and 7.

## Summary

Sorting orders the rows of a view by one or more columns. It never moves data: a view is an index vector over rows, and a sort produces a new vector. The order must be total and repeatable, the same from the in-memory executor and from any source, and it must not compare strings row against row: text is ranked once through a dictionary and then sorted as integers.

## Expected behaviour

| ID | Behaviour |
|---|---|
| SORT-B1 | A click on a column title sorts by that column: ascending, then descending, then not at all. |
| SORT-B2 | The column menu offers sort ascending, sort descending and clear sort, with the current one marked. |
| SORT-B3 | A click with Shift adds the column as a further key, or cycles it if it is already a key, leaving the other keys in place. A plain click replaces all keys. |
| SORT-B4 | The title shows an arrow for the direction and, with more than one key, the key's priority number. |
| SORT-B5 | The sort is part of the view query: a list of (column, direction). It is plain data, saved with the view and comparable (rule 5). |
| SORT-B6 | Nulls sort last in both directions (B21). |
| SORT-B7 | Not-a-number sorts after every number and before nulls, in both directions. |
| SORT-B8 | Ties are broken by row ID, so every sort is total and repeatable. The tie-break is ascending by row ID in both directions. |
| SORT-B9 | Text sorts by collation rank. The collator ranks the dictionary's distinct values once; rows sort by rank as integers (rule 7). The rank is cached until the column's data changes. |
| SORT-B10 | Text order ignores case and accents at the first level, with a natural-order option ("item 2" before "item 10"). |
| SORT-B11 | Choices sort by option order, not by label. Yes-or-no sorts false before true. Dates and date-times sort by time. |
| SORT-B12 | Clearing the sort returns the rows to source order. |
| SORT-B13 | Selection, the active cell and open groups are held by ID and survive a sort; the active cell is revealed after it. |
| SORT-B14 | A changed sort does not re-run the filter (B6). A changed filter re-sorts only what it must. |
| SORT-B15 | A sort that takes longer than 200 ms runs off the main thread, reports progress, and leaves the previous order on screen until it is ready. A newer request cancels an older one. |
| SORT-B16 | With grouping, groups order by the grouping column's own rule and rows sort inside each group; the null group is last. |
| SORT-B17 | A source that declares it sorts gets the sort keys pushed down with nulls-last stated explicitly; otherwise the engine sorts. |
| SORT-B18 | An edit to a sorted column's cell moves the row to its new place (or holds it in place until the edit session ends: see open question 2). |

## Edge cases

| ID | Case | Expected |
|---|---|---|
| SORT-E1 | Every value equal, or every value null | Source (row ID) order; no work beyond one pass. |
| SORT-E2 | Zero or one row | Unchanged; no panic. |
| SORT-E3 | `-0.0` and `0.0` | Equal; row ID decides. |
| SORT-E4 | Positive and negative infinity | Ordinary numbers at the two ends, before not-a-number. |
| SORT-E5 | The 64-bit integer bounds | Ordered correctly; no overflow in the key. |
| SORT-E6 | The same column given twice as a key | The second is ignored. |
| SORT-E7 | A key naming a column that no longer exists | Dropped with an error value; the rest of the sort applies. |
| SORT-E8 | A sorted column is hidden | The sort stays; the indicator is gone; the menu's "clear sort" still works from any column. |
| SORT-E9 | Text that differs only by case or accent: `resume`, `Resume`, `résumé` | Equal at the first level; row ID decides, unless a tie-break level is chosen. |
| SORT-E10 | Text with digits: `item 2`, `item 10`, `item 010` | With natural order on: 2, 10, 010 (or 010 beside 10: pin it). Off: by characters. |
| SORT-E11 | Empty text against null | Empty text is a value and sorts first; null sorts last. |
| SORT-E12 | Multiple-choice cells | Compared as sequences of option positions; an empty list sorts before any non-empty list. |
| SORT-E13 | JSON, bytes and custom values | A defined order (by text or by bytes) or sorting is refused for the type; never a panic. |
| SORT-E14 | Rows inserted while sorted | Each lands at its sorted place; a paste of many rows is one re-sort, not one per row. |
| SORT-E15 | The dictionary grows after the rank was cached | The rank is rebuilt; no stale rank is used. |
| SORT-E16 | A sort is requested while one is running | The older one is cancelled by generation; its result is never shown. |
| SORT-E17 | Descending with ties | Values reverse; rows that tie stay in ascending row-ID order. Descending is not "ascending reversed". |
| SORT-E18 | A header click that is really a resize or a drag | Does not sort. |

## Accessibility

- A sorted column's header carries the sort state (ascending, descending, none) and, with several keys, its priority in the description.
- A sort is announced when it finishes: "Sorted by Amount, descending, 1,204 rows".
- Sorting works from the keyboard: the header is reachable, Enter cycles the sort, Shift-Enter adds a key, and the menu has the same commands.
- Direction is shown by an arrow shape, not by colour.
- Focus stays on the same cell (by ID) after the sort, and that cell is revealed.

## References

**AG Grid.**
- The comparison of two rows across all keys, with the direction applied after the comparator: [`sort/rowNodeSorter.ts` L61](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/sort/rowNodeSorter.ts#L61) (`compareRowNodes`), and the full sort at [L56](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/sort/rowNodeSorter.ts#L56) (`doFullSortInPlace`).
- The click cycle and multi-sort with a modifier: [`sort/sortService.ts` L271](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/sort/sortService.ts#L271) (`progressSortFromEvent`), [L508](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/sort/sortService.ts#L508) (`getNextSortDirection`); the keys handed to the sorter: [L627](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/sort/sortService.ts#L627) (`getSortOptions`).
- The sort stage of the row pipeline, with an incremental path for changed rows: [`clientSideRowModel/sortStage.ts` L32](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/clientSideRowModel/sortStage.ts#L32) (`deltaSort` at L44).
- Text by a locale collator, as an option: [`sort/accentedSort.ts` L11](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/sort/accentedSort.ts#L11).
- Differences: nulls are first when ascending and last when descending, because the direction flips the whole comparison; the collator is called per comparison. Both break rules here (B21, rule 7).

**TanStack Table.**
- The sorted row model: [`row-sorting/createSortedRowModel.ts` L28](https://github.com/TanStack/table/blob/6d48b56fa6391526b9e38214e13b46e90d5e9501/packages/table-core/src/features/row-sorting/createSortedRowModel.ts#L28), with a per-column choice of where undefined goes at [L102](https://github.com/TanStack/table/blob/6d48b56fa6391526b9e38214e13b46e90d5e9501/packages/table-core/src/features/row-sorting/createSortedRowModel.ts#L102), and ties broken by original row index at the end of the comparator.
- Built-in comparators, including natural alphanumeric order: [`row-sorting/sortFns.ts` L76](https://github.com/TanStack/table/blob/6d48b56fa6391526b9e38214e13b46e90d5e9501/packages/table-core/src/features/row-sorting/sortFns.ts#L76) (`sortFn_alphanumeric`), [L167](https://github.com/TanStack/table/blob/6d48b56fa6391526b9e38214e13b46e90d5e9501/packages/table-core/src/features/row-sorting/sortFns.ts#L167) (`compareAlphanumeric`).
- Toggle logic, multi-sort limit and removal: [`row-sorting/rowSortingFeature.utils.ts` L254](https://github.com/TanStack/table/blob/6d48b56fa6391526b9e38214e13b46e90d5e9501/packages/table-core/src/features/row-sorting/rowSortingFeature.utils.ts#L254) (`column_toggleSorting`), [L391](https://github.com/TanStack/table/blob/6d48b56fa6391526b9e38214e13b46e90d5e9501/packages/table-core/src/features/row-sorting/rowSortingFeature.utils.ts#L391) (`column_getNextSortingOrder`); first direction chosen by value type at [L183](https://github.com/TanStack/table/blob/6d48b56fa6391526b9e38214e13b46e90d5e9501/packages/table-core/src/features/row-sorting/rowSortingFeature.utils.ts#L183) (numbers start descending).
- Lessons: the index tie-break is SORT-B8; "undefined last whatever the direction" is the option that matches B21; the multi-sort cap is worth having.

**Glide Data Grid.** No sorting. The grid reports a header click and the application reorders its own data: [`data-editor/data-editor.tsx` L229](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/data-editor/data-editor.tsx#L229) (`onHeaderClicked`). Lesson: with data behind a callback there is nothing for the grid to sort; this engine owns the pipeline instead.

**Handsontable.**
- The plugin: [`plugins/columnSorting/columnSorting.ts` L571](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/plugins/columnSorting/columnSorting.ts#L571) (`sort`), next state on a click at [L865](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/plugins/columnSorting/columnSorting.ts#L865) (`getNextSortConfig`).
- Empty cells go to the end in both directions unless `sortEmptyCells` is set: [`sortFunction/default.ts` L123](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/plugins/columnSorting/sortFunction/default.ts#L123).
- One comparator built per sort run and keys extracted once: [`rootComparator.ts` L32](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/plugins/columnSorting/rootComparator.ts#L32), [`sortService/engine.ts` L23](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/plugins/columnSorting/sortService/engine.ts#L23).
- Rows are not moved: the sort writes an index mapping: [`translations/indexMapper.ts`](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/translations/indexMapper.ts).
- Lessons: empties-last by default agrees with B21; "extract keys once" is the same idea as the key vectors here.

**MUI X.**
- Comparators and the null rule: [`sorting/gridSortingUtils.ts` L174](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/hooks/features/sorting/gridSortingUtils.ts#L174) (`gridNilComparator`: nulls first ascending), a shared collator at [L188](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/hooks/features/sorting/gridSortingUtils.ts#L188), the multi-key applier at [L139](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/hooks/features/sorting/gridSortingUtils.ts#L139), and the click cycle at [L161](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/hooks/features/sorting/gridSortingUtils.ts#L161).
- The hook that owns the sort model: [`sorting/useGridSorting.ts` L190](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/hooks/features/sorting/useGridSorting.ts#L190) (`sortColumn`).
- Lesson: the sort model as a small serializable list is the same shape as `Vec<SortKey>`.

**Perspective.**
- The multi-key comparator over scalar rows: [`cpp/multi_sort.cpp` L195](https://github.com/perspective-dev/perspective/blob/27b269b77807184a9c597c618fa014dadb9184b2/rust/perspective-server/cpp/perspective/src/cpp/multi_sort.cpp#L195), with not-a-number handling at [L125](https://github.com/perspective-dev/perspective/blob/27b269b77807184a9c597c618fa014dadb9184b2/rust/perspective-server/cpp/perspective/src/cpp/multi_sort.cpp#L125).
- Sort types, including by absolute value: [`include/perspective/base.h` L250](https://github.com/perspective-dev/perspective/blob/27b269b77807184a9c597c618fa014dadb9184b2/rust/perspective-server/cpp/perspective/src/include/perspective/base.h#L250); the client's form: [`config/sort.rs` L27](https://github.com/perspective-dev/perspective/blob/27b269b77807184a9c597c618fa014dadb9184b2/rust/perspective-client/src/rust/config/sort.rs#L27).
- The flat context applying a sort to its traversal: [`cpp/context_zero.cpp` L483](https://github.com/perspective-dev/perspective/blob/27b269b77807184a9c597c618fa014dadb9184b2/rust/perspective-server/cpp/perspective/src/cpp/context_zero.cpp#L483).
- The grid's header click: plain click replaces, a modifier appends, Shift sorts by absolute value: [`event_handlers/sort.ts` L32](https://github.com/perspective-dev/perspective/blob/27b269b77807184a9c597c618fa014dadb9184b2/packages/viewer-datagrid/src/ts/event_handlers/sort.ts#L32).
- Lessons: sorting by a column that is not shown, and by absolute value, are both expressible as named sort functions in the query (B6).

**Rust and the same UI framework.**
- Component table: the table tracks which columns are sorted and their order, draws the icon, and asks the delegate to do the sort: [`component/src/table/state.rs` L1711](https://github.com/longbridge/gpui-kit/blob/9c23699cebdf9222964a41dd12e9825ada246fde/crates/component/src/table/state.rs#L1711) (`perform_sort`; the cycle is none, descending, ascending), multi-sort switch at [L594](https://github.com/longbridge/gpui-kit/blob/9c23699cebdf9222964a41dd12e9825ada246fde/crates/component/src/table/state.rs#L594), the icon at [L2250](https://github.com/longbridge/gpui-kit/blob/9c23699cebdf9222964a41dd12e9825ada246fde/crates/component/src/table/state.rs#L2250); the delegate's calls: [`delegate.rs` L29](https://github.com/longbridge/gpui-kit/blob/9c23699cebdf9222964a41dd12e9825ada246fde/crates/component/src/table/delegate.rs#L29), [L43](https://github.com/longbridge/gpui-kit/blob/9c23699cebdf9222964a41dd12e9825ada246fde/crates/component/src/table/delegate.rs#L43); the state enum: [`column.rs` L289](https://github.com/longbridge/gpui-kit/blob/9c23699cebdf9222964a41dd12e9825ada246fde/crates/component/src/table/column.rs#L289).
- The editor's table and the immediate-mode tables have no sorting; the caller sorts its rows.
- Lesson: Shift-click to add a key, and Shift-Enter on a focused header, are the gestures users of this framework's tables already have.

## Implementation strategy

**What exists.** `ViewQuery.sort` is `Vec<SortKey>`. `grid-query` builds one key vector per sort column (`keys`: a class byte for value, not-a-number or null, then a 64-bit rank; direction inverts the rank only, so nulls and not-a-number stay last) and sorts with a stable radix sort from the last key to the first over an index vector that starts in row order, which gives the row-ID tie-break. Text keys come from `TextColumn::ranks()`: the dictionary folded for case and accents, ordered once and cached. The view sorts on a title click (ascending, descending, none), from the menu, and draws the direction.

**What is missing, in order.**

1. **Multi-sort gesture and indicator** (SORT-B3, B4). Shift-click appends or cycles; plain click replaces. Draw the priority number when there are two or more keys. Cap the keys at a small number and say so. View-only work; the executor already takes several keys.
2. **Keyboard and announcements.** Header focus, Enter and Shift-Enter; the announcement on completion. Depends on the semantic shadow.
3. **Collation** (SORT-B9, B10). Replace "folded bytes" with a real collation key per distinct value: build keys for the dictionary's distinct values, sort them once, store the rank. Natural order is a variant of the key (digit runs compared by value). The collator is a dependency, so it sits behind a trait in `grid-core` with the simple folding collator as the default and the locale one in an adapter crate; `cargo xtask deps` keeps the headless crates clean (rule 3). Name the collation in the query so a source can be asked to use the same one (B21).
4. **Background execution** (SORT-B15). The executor already works over a snapshot. Add a generation counter, run on a background thread when the row count is past a threshold found by measurement, report progress, and swap the index vector in when done. The view keeps drawing the old vector meanwhile.
5. **Incremental re-sort** (SORT-E14, B18). For a change set of k rows, remove them from the order, sort the k, and merge: O(n + k log k) and no key rebuild for untouched rows. Fall back to a full sort above a fraction of n.
6. **Pushdown** (SORT-B17). When `Capabilities` says a source sorts, send the keys with nulls-last explicit and the collation name; when it cannot honour either, sort here.
7. **Sort inside groups** (SORT-B16): already the pipeline's order (sort, then group); state it in a test.

**Numbers.** Each step that touches the executor comes with `cargo run --release -p grid-query --example bench`: one numeric key (budget 150 ms at one million rows; measured 51 ms), two keys (200 ms; 68 ms), first text sort with 250,000 distinct values (1.5 s; 1,071 ms), later text sorts (150 ms; about 50 ms).

## Open questions

1. **First direction for numbers and dates.** Some references start numbers descending. Recommended: always ascending first; one rule is easier to learn and to announce.
2. **Does an edit move its row at once?** Moving it under the user's cursor is disorienting; holding it makes the order briefly wrong. Recommended: move at once and keep the active cell (by ID) revealed, since selection already follows the row.
3. **A tie-break level for text.** After first-level equality, should case and accents order the ties before row ID? Recommended: no; row ID keeps the rule in B21 simple.
4. **A cap on sort keys.** Recommended: eight.
