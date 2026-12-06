# Sort: QA plan

Feature: [sort.md](sort.md). Layers: `H` headless test in `grid-query`, `V` headless window test in `grid-gpui`, `M` by hand. "Covers" names the requirement.

## Fixtures

- **S-PEOPLE**: twelve rows with columns `name` (text), `age` (integer), `score` (float), `joined` (date), `level` (choice: Low, Medium, High), `active` (yes-or-no). Row IDs 1 to 12 in source order. Two rows share each age; one row is null in every column.
- **S-FLOAT**: floats `3.5, -1, 0.0, -0.0, +inf, -inf, NaN, NaN, null, null, 1e-300, 1e300`.
- **S-INT**: integers including both 64-bit bounds, `-1`, `0`, `1` and null.
- **S-TEXT**: `resume, Resume, résumé, RESUME, zebra, Ärger, arger, "", null, item 2, item 10, item 010, a b, a-b, ａ (full width)`.
- **S-BIG(n)**: `n` rows, seeded: an integer column with 1,000 distinct values, a float column, a text column with `n / 4` distinct values.
- "Order" in an expected result is the list of row IDs.

## 1. One key

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| SORT-Q1 | H | B5 | S-PEOPLE by `age` ascending | Ages non-decreasing; the null row last |
| SORT-Q2 | H | B5, E17 | The same, descending | Ages non-increasing; the null row last; within each pair of equal ages the lower row ID is first |
| SORT-Q3 | H | B8 | Sort by `age` ascending twice, and on a clone of the table | The same order every time |
| SORT-Q4 | H | B12 | Sort, then clear the sort | Row IDs 1 to 12 |
| SORT-Q5 | H | B6 | S-INT ascending and descending | Null last both times; the bounds at the two ends |
| SORT-Q6 | H | E5 | S-INT: compare the minimum against `-1` and the maximum against `1` | Correct; no wrap in the key |
| SORT-Q7 | H | B7, E4 | S-FLOAT ascending | `-inf, -1, 0.0 and -0.0 by row ID, 1e-300, 3.5, 1e300, +inf, NaN, NaN, null, null` |
| SORT-Q8 | H | B7, E17 | S-FLOAT descending | Numbers reversed; then the two not-a-number rows in row-ID order; then the two nulls in row-ID order |
| SORT-Q9 | H | E3 | S-FLOAT: positions of `0.0` and `-0.0` in both directions | Adjacent, lower row ID first both times |
| SORT-Q10 | H | B11 | S-PEOPLE by `level` ascending | Low, Medium, High, null; not alphabetical |
| SORT-Q11 | H | B11 | By `active` ascending and descending | false then true then null; true then false then null |
| SORT-Q12 | H | B11 | By `joined` across the epoch and a leap day | Chronological |
| SORT-Q13 | H | E1 | A column where every value is equal; one where every value is null | Row-ID order in both directions |
| SORT-Q14 | H | E2 | Tables of zero rows and of one row | Empty; the one row; no panic |
| SORT-Q15 | H | E12 | A multiple-choice column: `[], [Low], [Low, High], [Medium], null` | Empty list first, then by option positions in sequence, null last |
| SORT-Q16 | H | E13 | Sort by a JSON, a bytes and a custom column | The documented order or `Unsupported`; no panic |

## 2. Text

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| SORT-Q17 | H | B10, E9 | S-TEXT ascending: positions of `resume`, `Resume`, `résumé`, `RESUME` | Adjacent, in row-ID order |
| SORT-Q18 | H | B10 | S-TEXT: `Ärger` and `arger` | Adjacent, before `zebra` |
| SORT-Q19 | H | E11 | S-TEXT: empty text and null | Empty text first, null last, in both directions |
| SORT-Q20 | H | E10 | S-TEXT with natural order off, then on: `item 2`, `item 10`, `item 010` | Off: by characters (`item 010, item 10, item 2`). On: `item 2` before the tens; the order of `10` and `010` is pinned |
| SORT-Q21 | H | B10 | `a b` against `a-b`; full-width `ａ` against `a` | Pinned for the folding collator; revisited when a locale collator lands |
| SORT-Q22 | H | B9, rule 7 | Sort S-BIG(100,000) by text and count string comparisons made by the sort | Proportional to distinct values times its logarithm, not to rows times its logarithm; rows are ordered by integer rank |
| SORT-Q23 | H | B9 | Sort by text twice; count rank builds | One |
| SORT-Q24 | H | E15 | Sort by text, add a row with a new distinct value, sort again | The new value is in its place; the rank was rebuilt once |
| SORT-Q25 | H | B9 | Sort by text, edit a cell to a value already in the dictionary, sort again | Correct order; no rebuild is needed, and none happens if the dictionary did not grow |
| SORT-Q26 | H | B10 | Text holding combining marks, right-to-left runs, emoji, and a megabyte-long value | A total order; no panic |
| SORT-Q27 | H | B9 | Two text columns that share no dictionary, same values | The same order from each |

## 3. Several keys

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| SORT-Q28 | H | B5 | S-PEOPLE by `age` ascending then `name` ascending | Within equal ages, names in order |
| SORT-Q29 | H | B5 | `age` descending then `name` ascending | Ages fall; names rise within each age |
| SORT-Q30 | H | B6 | `level` ascending then `score` descending, with nulls in both | Null levels last; inside a level, null scores last |
| SORT-Q31 | H | B8 | Three keys that still leave ties | Row ID decides; identical across runs |
| SORT-Q32 | H | E6 | `age` ascending, then `age` descending | The same as `age` ascending alone |
| SORT-Q33 | H | E7 | A key naming an unknown column, alone and with a valid key | An error value for the unknown column; no panic; the documented result for the pair |
| SORT-Q34 | H | B5 | Eight keys; then one more than the cap | Eight apply; the ninth is refused or ignored as documented |
| SORT-Q35 | H | B5 | Property: for seeded random tables and key lists, compare against a naive comparison sort that implements B21 literally | Identical order, 1,000 cases |
| SORT-Q36 | H | B5 | Serialize a query with three sort keys and read it back | Equal |

## 4. Pipeline

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| SORT-Q37 | H | B14 | Filter then sort; change only the sort; count stage runs | The filter stage ran once |
| SORT-Q38 | H | B14 | Change only the filter | Filter and sort re-run; the text rank is not rebuilt |
| SORT-Q39 | H | B14 | Sort with a filter that matches nothing, and one that matches one row | Empty; that row |
| SORT-Q40 | H | B16 | Group by `level`, sort by `age` descending | Groups Low, Medium, High, null; ages fall inside each |
| SORT-Q41 | H | B16 | Group by `level` and sort by `level` descending | Groups High, Medium, Low, then null last |
| SORT-Q42 | H | E14 | Sorted by `age`; insert a row; insert 1,000 rows in one batch | Each at its place; the batch causes one re-sort |
| SORT-Q43 | H | B18 | Sorted by `age`; edit one row's age to the largest; to null | The row moves to the end of the values; then to the nulls |
| SORT-Q44 | H | E14 | Sorted; delete the first, a middle and the last row | The others keep their order |
| SORT-Q45 | H | B18 | Incremental re-sort against a full re-sort after seeded random edits | The same order |
| SORT-Q46 | H | B15, E16 | Start a sort of S-BIG(1,000,000); request another before it ends | The first result is never delivered; the second is |
| SORT-Q47 | H | B15 | A long sort with a progress callback | Progress is monotonic and ends at completion; the previous result stays readable meanwhile |
| SORT-Q48 | H | B17 | A source that declares it sorts: read the request it receives | The keys, nulls-last stated, the collation named |
| SORT-Q49 | H | B17 | A source that sorts numbers but not this collation | The engine sorts the text key itself; the result equals the memory executor's |
| SORT-Q50 | H | B21 | Run the shared-semantics suite against the memory executor and a test source | Both pass the same cases |
| SORT-Q51 | H | perf | Bench at one million rows: one numeric key, two keys, first and later text sorts | Within B16; numbers recorded, not asserted in CI |

## 5. The view

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| SORT-Q52 | V | B1 | Click the `age` title three times | Ascending, descending, none; the query's sort list matches each time |
| SORT-Q53 | V | B1, B4 | After each click, read the title's indicator | Up arrow, down arrow, none |
| SORT-Q54 | V | B1 | Click `age`, then click `name` | Only `name` is a key |
| SORT-Q55 | V | B3 | Click `age`, Shift-click `name`, Shift-click `name` again, and a third time | Two keys; `name` descending; `name` removed and `age` remains |
| SORT-Q56 | V | B4 | With two keys, read both titles | Arrows plus priorities 1 and 2; with one key, no number |
| SORT-Q57 | V | B2 | Open the column menu on a sorted column | The current direction is marked; "Clear sort" is enabled; on an unsorted grid it is disabled |
| SORT-Q58 | V | B2 | Choose "Sort descending" from the menu on another column | That column is the only key, descending |
| SORT-Q59 | V | E18 | Press on a title's resize edge and release; drag a title a few pixels and release; drag it to reorder | No sort in any of the three |
| SORT-Q60 | V | B13 | Select a range and an active cell, then sort | The same cells (by ID) are selected; the active cell is visible |
| SORT-Q61 | V | B13 | Scroll to the middle, sort | The active cell is revealed; with no active cell, the view goes to the top |
| SORT-Q62 | V | B13 | Open an editor, then click a title | The edit commits (or the sort is refused if the text is invalid); never a lost edit |
| SORT-Q63 | V | E8 | Sort by `age`, hide `age` | Rows stay sorted; no indicator; "Clear sort" from another column's menu works |
| SORT-Q64 | V | B5 | Reorder columns, then read the query | The sort keys are unchanged (they name columns by ID) |
| SORT-Q65 | V | B1 | Click the title of a pinned column, and of the last column scrolled into view | Both sort |
| SORT-Q66 | V | B15 | Sort a large table with a slowed executor | The old order is drawn until the new one arrives; a progress mark shows after 200 ms |
| SORT-Q67 | V | a11y | Focus a header from the keyboard; press Enter, then Shift-Enter on another | Sorts; adds a key |
| SORT-Q68 | V | a11y | Read the header's accessible state after each sort | Ascending, descending or none, with the priority when there are several keys |
| SORT-Q69 | V | perf | Sort, then draw; read shapes | Only cells new to the viewport are shaped; kept lines by row ID are reused |

## 6. By hand

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| SORT-Q70 | M | B4 | Look at the indicators in the light and dark themes, at every density, in a narrow column | Legible; never over the title's text; the title truncates first |
| SORT-Q71 | M | B15 | Sort a ten-million-row text column for the first time | The grid stays responsive; progress shows; scrolling the old order works |
| SORT-Q72 | M | a11y | With a screen reader, sort by two columns | Each change is announced with column, direction and row count |
| SORT-Q73 | M | B1 | Click titles quickly, alternating columns | Every click registers; the final state matches the last click |

## Exit criteria

- Every `H` and `V` case is a passing test named by its ID; property tests use fixed seeds.
- Q7, Q8, Q17 to Q21 are also cases in the shared-semantics reference suite (B21), so every source adapter runs them.
- Bench numbers for Q51 are in `docs/status.md` for main and for the branch.
