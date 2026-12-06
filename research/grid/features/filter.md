# Filter

Prefix `FILT`. QA plan: [filter-qa.md](filter-qa.md). Specification: B6 (the view query, facets, executor notes), B9 (filtering UI), B16 (budgets), B21 (shared semantics).

## Summary

Filtering decides which rows a view shows. It has three faces: typed conditions on columns combined in a tree of AND, OR and NOT; a quick search across columns; and the menus that build both. Like sort it never touches data: a filter produces a bitmap over rows, and the bitmap feeds the rest of the pipeline. The semantics must be the same from the in-memory executor and from any source.

## Expected behaviour

| ID | Behaviour |
|---|---|
| FILT-B1 | A filter is a tree: `All`, `Any` and `Not` over leaves. A leaf tests one column: a comparison against a value, membership in a set of values, or "is null". It is plain data (rule 5). |
| FILT-B2 | Comparisons: equal, not equal, less, less or equal, greater, greater or equal, for every ordered type; contains, starts with, ends with for text. |
| FILT-B3 | Text "contains", "starts with", "ends with" and search ignore case and accents by default; exact is an option per filter (B21). |
| FILT-B4 | Null fails every comparison, including "not equal". "Is null" matches only null; "is empty" matches null and empty text (B21). |
| FILT-B5 | Set filter: a row passes if its value is one of the chosen values. A "(blank)" entry selects nulls. |
| FILT-B6 | An empty `All` keeps every row; an empty `Any` keeps none; an absent filter keeps every row. |
| FILT-B7 | Quick search: text typed in the bar keeps rows that hold it in any searchable column. Several words must all be found, each in any column. |
| FILT-B8 | Search and the column filter combine with AND. |
| FILT-B9 | Per-column filter menu by type: text conditions, number comparisons and ranges, date presets and ranges, a checklist of distinct values with counts. |
| FILT-B10 | Facets: for a column's menu, the distinct values with counts, and numeric ranges, are computed against the *other* columns' filters, so the list shows what choosing would give (B6). |
| FILT-B11 | A filter builder edits the tree with nested groups. |
| FILT-B12 | Find in grid: step to the next and previous match without hiding rows. |
| FILT-B13 | A filtered column's header shows a mark; the status bar shows "n of m rows" and a way to clear all filters. |
| FILT-B14 | Selection, the active cell and expansion are held by ID. A selected row that is filtered out stays selected and reappears selected. The active cell moves to the nearest shown row. |
| FILT-B15 | A changed filter does not rebuild what it did not touch: the dictionary and its rank stay; the sort re-runs only over the new rows (B6). |
| FILT-B16 | Filters run over bitmaps and combine with bitwise operations; text conditions test each distinct value once and look rows up by code (B6). |
| FILT-B17 | Relative date filters ("today", "this week") use the view's time zone and week start (B21). |
| FILT-B18 | A source that declares it filters gets the tree pushed down; otherwise the engine filters the loaded rows. |
| FILT-B19 | With grouping, a group is shown when any of its rows passes; aggregates are over the rows that pass. |
| FILT-B20 | A long filter runs off the main thread, is cancelable by generation, and typing in the search bar never queues stale work. |

## Edge cases

| ID | Case | Expected |
|---|---|---|
| FILT-E1 | `Not` over a comparison, with nulls in the column | Today the bitmap is inverted, so `Not(age > 5)` keeps nulls though `age <= 5` does not. Decide and state it: see open question 1. |
| FILT-E2 | Text "equals" | Today exact (case and accents matter) while "contains" folds. B21 names only search and contains. See open question 2. |
| FILT-E3 | A comparison value of the wrong type (text against a number column) | Matches nothing, or is refused with `WrongType`; never a panic. Pick one: refusal is clearer in a menu. |
| FILT-E4 | A comparison against null (`age = null`) | Matches nothing; "is null" is the test for null. |
| FILT-E5 | Not-a-number | Fails every ordered comparison; passes "not equal"; `x = NaN` matches nothing. |
| FILT-E6 | Integer column against a float value, `age > 29.5` | Compared as numbers. Watch integers past 2^53: compare exactly, not through a float. |
| FILT-E7 | Empty search text, or only spaces | No filter. |
| FILT-E8 | Search text with accents, mixed case, or a ligature | Folded on both sides: `resume` finds `Résumé`. |
| FILT-E9 | Search for digits | Today only text and choice columns are searched. Decide whether numbers and dates match by their formatted text. |
| FILT-E10 | A filter naming a column that no longer exists | An error value (`UnknownColumn`); the view keeps its last result and says so. |
| FILT-E11 | A filter on a hidden column | Still applies; the status bar is the only cue, so it must name the column. |
| FILT-E12 | Deeply nested or very wide trees | A depth limit with an error value; no stack overflow. |
| FILT-E13 | A set filter with 100,000 values | Tested by code set, not by 100,000 passes. |
| FILT-E14 | Facet list of a column with a million distinct values | Capped, with a search box and "showing first n". |
| FILT-E15 | An edit makes a shown row fail the filter | The row leaves at once, or stays until the filter is next applied. See open question 3. |
| FILT-E16 | A row is inserted that fails the filter | Not shown; the status bar count of total rows grows. |
| FILT-E17 | Filter leaves zero rows | An empty body with a message and a "clear filters" action; headers stay. |
| FILT-E18 | Multiple-choice column, "is one of" | Passes when any of the cell's choices is chosen; "has all of" is a separate operator. |
| FILT-E19 | Date-time compared with a date | The date means the whole day in the view's zone. |
| FILT-E20 | "This week" across a zone change or a year boundary | Uses the view's zone and week start; the bounds are computed once per evaluation. |

## Accessibility

- Every menu control has a label; the operator list and the value field are reachable in order by Tab.
- Applying or clearing a filter announces the result: "Filtered: 42 of 1,204 rows".
- A filtered header's state is in its description, not only in an icon.
- The search bar opens from the keyboard, announces the match count as it changes (politely, not on every keystroke), and Escape closes it and restores every row.
- The checklist of values supports type-ahead, Space to toggle, and "select all".
- The empty state is a real element with its action, so it can be reached and activated.

## References

**AG Grid.**
- One gate for every row: [`filter/filterManager.ts` L342](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/filter/filterManager.ts#L342) (`doesRowPassFilter`, which can skip one column for facet lists), applied by the pipeline stage at [`clientSideRowModel/filterStage.ts` L17](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/clientSideRowModel/filterStage.ts#L17).
- Column filter models: [`filter/columnFilterService.ts` L328](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/filter/columnFilterService.ts#L328) (`setModel`).
- Simple filters with up to two conditions joined by AND or OR: [`provided/simpleFilterHandler.ts` L115](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/filter/provided/simpleFilterHandler.ts#L115); how nulls answer each operator, by option: [`provided/scalarFilterHandler.ts` L20](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/filter/provided/scalarFilterHandler.ts#L20); text is lower-cased unless case-sensitive: [`provided/text/textFilterHandler.ts` L62](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/filter/provided/text/textFilterHandler.ts#L62).
- Quick filter: words split on spaces, each matched against a cached row text: [`filter/quickFilterService.ts` L115](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/filter/quickFilterService.ts#L115).
- Set filter (enterprise): the value list and which values remain available under other filters: [`setFilter/setValueModel.ts` L48](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-enterprise/src/setFilter/setValueModel.ts#L48) (`refreshAvailable` at L340), the test: [`setFilter/setFilterHandler.ts`](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-enterprise/src/setFilter/setFilterHandler.ts).
- Advanced filter (enterprise): a typed expression with a parser: [`advancedFilter/advancedFilterService.ts` L142](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-enterprise/src/advancedFilter/advancedFilterService.ts#L142), [`filterExpressionParser.ts`](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-enterprise/src/advancedFilter/filterExpressionParser.ts).
- Lessons: "pass every filter except this column's" is exactly the facet rule in B6; null behaviour as five separate options is what one rule in B21 avoids.

**TanStack Table.**
- The filtered row model: [`column-filtering/createFilteredRowModel.ts` L32](https://github.com/TanStack/table/blob/6d48b56fa6391526b9e38214e13b46e90d5e9501/packages/table-core/src/features/column-filtering/createFilteredRowModel.ts#L32); tree rows filtered from leaves or roots: [`filterRowsUtils.ts` L15](https://github.com/TanStack/table/blob/6d48b56fa6391526b9e38214e13b46e90d5e9501/packages/table-core/src/features/column-filtering/filterRowsUtils.ts#L15).
- Built-in tests, each with a rule for when a value means "no filter": [`column-filtering/filterFns.ts` L116](https://github.com/TanStack/table/blob/6d48b56fa6391526b9e38214e13b46e90d5e9501/packages/table-core/src/features/column-filtering/filterFns.ts#L116) (`filterFn_includesString`).
- Global filter: [`global-filtering/globalFilteringFeature.utils.ts` L61](https://github.com/TanStack/table/blob/6d48b56fa6391526b9e38214e13b46e90d5e9501/packages/table-core/src/features/global-filtering/globalFilteringFeature.utils.ts#L61).
- Facets: [`column-faceting/createFacetedUniqueValues.ts`](https://github.com/TanStack/table/blob/6d48b56fa6391526b9e38214e13b46e90d5e9501/packages/table-core/src/features/column-faceting/createFacetedUniqueValues.ts), [`createFacetedMinMaxValues.ts`](https://github.com/TanStack/table/blob/6d48b56fa6391526b9e38214e13b46e90d5e9501/packages/table-core/src/features/column-faceting/createFacetedMinMaxValues.ts), over rows filtered by the other columns: [`createFacetedRowModel.ts`](https://github.com/TanStack/table/blob/6d48b56fa6391526b9e38214e13b46e90d5e9501/packages/table-core/src/features/column-faceting/createFacetedRowModel.ts).
- Lessons: the filter value is normalised once before any row is tested (fold the needle once); facets are a row model of their own.

**Glide Data Grid.** No row filtering; the application filters its data. It has find-in-grid: [`internal/data-grid-search/data-grid-search.tsx` L54](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/internal/data-grid-search/data-grid-search.tsx#L54), which reads cells in batches and reports results with a current index. Lesson: that is FILT-B12: highlight and step, without hiding rows.

**Handsontable.**
- The plugin: [`plugins/filters/filters.ts` L1695](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/plugins/filters/filters.ts#L1695) (`addCondition`), [L2101](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/plugins/filters/filters.ts#L2101) (`filter`).
- Conditions per column, each column AND or OR: [`conditionCollection.ts` L90](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/plugins/filters/conditionCollection.ts#L90) (`isMatch`); the pass over rows: [`dataFilter.ts` L40](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/plugins/filters/dataFilter.ts#L40).
- Named conditions: [`condition/contains.ts` L25](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/plugins/filters/condition/contains.ts#L25) (lower-cased by locale), [`condition/byValue.ts` L23](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/plugins/filters/condition/byValue.ts#L23), [`condition/empty.ts` L22](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/plugins/filters/condition/empty.ts#L22).
- Rows are hidden through a trimming map, not removed: [`translations/maps/trimmingMap.ts`](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/translations/maps/trimmingMap.ts).
- Lessons: conditions as named registry entries match B6; columns are always ANDed there, which is why B6 has a real tree.

**MUI X.**
- The model: items plus one logic operator: [`models/gridFilterItem.ts`](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/models/gridFilterItem.ts); cleaning and applying it: [`filter/gridFilterUtils.ts` L173](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/hooks/features/filter/gridFilterUtils.ts#L173) (`sanitizeFilterModel`), [L500](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/hooks/features/filter/gridFilterUtils.ts#L500) (`buildAggregatedFilterApplier`), [L544](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/hooks/features/filter/gridFilterUtils.ts#L544) (`passFilterLogic`).
- Accents removed as an option: [L238](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/hooks/features/filter/gridFilterUtils.ts#L238) (`removeDiacritics`).
- Operators by type: text [`gridStringOperators.ts` L67](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/colDef/gridStringOperators.ts#L67), numbers [`gridNumericOperators.ts` L34](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/colDef/gridNumericOperators.ts#L34), dates [`gridDateOperators.ts` L55](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/colDef/gridDateOperators.ts#L55).
- Lessons: operators belong to the column type (TYPE-B7); an incomplete item (operator chosen, no value yet) is not a filter and must not hide rows.

**Perspective.**
- The operators: [`include/perspective/base.h` L222](https://github.com/perspective-dev/perspective/blob/27b269b77807184a9c597c618fa014dadb9184b2/rust/perspective-server/cpp/perspective/src/include/perspective/base.h#L222); a filter term: [`cpp/filter.cpp` L22](https://github.com/perspective-dev/perspective/blob/27b269b77807184a9c597c618fa014dadb9184b2/rust/perspective-server/cpp/perspective/src/cpp/filter.cpp#L22).
- The client's form, a triple of column, operator and scalar or list: [`config/filters.rs` L103](https://github.com/perspective-dev/perspective/blob/27b269b77807184a9c597c618fa014dadb9184b2/rust/perspective-client/src/rust/config/filters.rs#L103); AND or OR over all terms: [`config/view_config.rs` L138](https://github.com/perspective-dev/perspective/blob/27b269b77807184a9c597c618fa014dadb9184b2/rust/perspective-client/src/rust/config/view_config.rs#L138).
- The filter row in the settings panel, with a value dropdown: [`filter_dropdown.rs`](https://github.com/perspective-dev/perspective/blob/27b269b77807184a9c597c618fa014dadb9184b2/rust/perspective-viewer/src/rust/components/settings_panel/column_selector/config_selector/filter_dropdown.rs).
- Lesson: a filter as a serializable triple that a server can run is the same contract as `ViewQuery` to a windowed source.

**Rust and the same UI framework.** None of the native tables filters rows. The component table and the editor's table leave it to the caller (the editor's `column_filter` is a column visibility mask: [`ui/src/components/data_table.rs` L402](https://github.com/zed-industries/zed/blob/ce8287d2db6a529656c58b26161187b499652caf/crates/ui/src/components/data_table.rs#L402)). The filter menus here are built from the component library's ordinary inputs, popovers and lists (B8, "chrome").

## Implementation strategy

**What exists.** `grid-core` has `Filter::{All, Any, Not, Is, OneOf, IsNull}` and `Compare::{Eq, Ne, Lt, Le, Gt, Ge, Contains, StartsWith}`. `grid-query::filter::matching` returns a `Bitmap`: typed fast paths for integer and float columns, text conditions evaluated once per dictionary entry and looked up by code, exact text equality by code, a generic path through `compare` for the rest. `search` folds the needle and matches text and choice columns. The view has a search bar (Command-F) that narrows rows. There are no column menus, no builder, no facets on main.

**What is missing, in order.**

1. **Close the semantics** before any UI depends on them: add ends-with and is-empty; decide open questions 1 and 2 and write the answers into B21; refuse a mistyped value (FILT-E3); compare integers with floats exactly (FILT-E6); add a depth limit (FILT-E12). All headless, all in the shared-semantics suite.
2. **Set filter over codes** (FILT-E13). For text and choice columns turn the chosen values into a code set once and test `codes[row]` against a bitmap of codes. `OneOf` today runs one pass per value.
3. **Facets** (FILT-B10). `facets(table, query, column)`: evaluate the filter tree with that column's leaves removed, then count codes (text, choice) or take minimum and maximum (numbers, dates) over the surviving rows. "That column's leaves" needs a precise rule for nested trees: remove a leaf only when it sits under top-level `All`; otherwise keep the tree whole. Cap the list (FILT-E14).
4. **Column filter menu** (FILT-B9), in `grid-gpui` from library parts: operator select and value input by type; the checklist fed by facets; apply on change with a short settle delay driven by the frame clock, not a timer (rule 10).
5. **Status and header marks** (FILT-B13), and the empty state (FILT-E17).
6. **Search words and scope** (FILT-B7, E9): split on whitespace, AND the words; search formatted text of non-text columns through the type's formatter, behind a per-column "searchable" flag.
7. **Find in grid** (FILT-B12): the same matcher, but the bitmap is used to step and highlight instead of to hide.
8. **Builder** (FILT-B11), relative dates (FILT-B17), pushdown (FILT-B18) and background runs (FILT-B20) follow, each small once the above is in.

**Where things live.** The tree, operators and facets are in `grid-core` and `grid-query` (headless). Operators offered per type come from the type definition ([typed-columns.md](typed-columns.md), step 4). Menus are in `grid-gpui`. Nothing in a menu holds a closure in the query.

**Numbers.** Bench at one million rows: numeric predicate (budget 50 ms; measured 5.8 ms), text contains (150 ms; 16 to 69 ms). Facets get a new bench line with a budget of the same order as one filter pass.

## Open questions

1. **`Not` and nulls.** Two-valued (today: `Not` inverts the bitmap, so nulls pass) or three-valued as in SQL (null stays out)? Recommended: three-valued, because a pushed-down filter will behave that way in any SQL source and B21 requires agreement. Cost: a second "known" bitmap per node.
2. **Text equality.** Fold like "contains", or exact? Recommended: fold by default with the same per-filter "exact" option, so a set filter built from facets and a typed "equals" agree.
3. **Edits against a live filter.** Recommended: the row stays until the filter is re-applied or the edit session ends, with a mark; a row that vanishes on Enter looks like data loss.
4. **Does search hide rows or only highlight?** Today it hides. Recommended: keep hiding in the search bar, and add find-in-grid as the second mode.
