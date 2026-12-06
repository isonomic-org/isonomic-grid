# Filter: QA plan

Feature: [filter.md](filter.md). Layers: `H` headless test in `grid-query`, `V` headless window test in `grid-gpui`, `M` by hand. "Covers" names the requirement.

## Fixtures

- **F-PEOPLE**: twelve rows: `name` (text), `city` (text, four distinct values, one empty text, one null), `age` (integer, two nulls), `score` (float with one not-a-number and one null), `joined` (date), `seen` (date-time), `level` (choice: Low, Medium, High), `tags` (multiple choice), `active` (yes-or-no).
- **F-TEXT**: `Résumé, resume, RESUME, straße, STRASSE, İstanbul, istanbul, ﬁle, file, "", "  ", null`.
- **F-BIG(n)**: `n` rows, seeded: integers with 1,000 distinct values, floats, text with `n / 4` distinct values.
- Helpers: `is(column, compare, value)`, `one_of(column, values)`, `null(column)`, `all`, `any`, `not`. "Rows" in an expected result is the set of row IDs.

## 1. Comparisons

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| FILT-Q1 | H | B2 | `age` with each of the six comparisons against a value present in the data | The six expected sets; equal and not-equal partition the non-null rows |
| FILT-Q2 | H | B4 | Each of the six against F-PEOPLE; look at the null-age rows | In none of the six results |
| FILT-Q3 | H | B4 | `null(age)`; `not(null(age))` | Exactly the two null rows; exactly the other ten |
| FILT-Q4 | H | E4 | `is(age, Eq, Null)`, and with every other comparison | No rows |
| FILT-Q5 | H | E5 | `score`: each comparison against 1.0; `is(score, Eq, NaN)`; `is(score, Ne, NaN)` | The not-a-number row passes only "not equal"; `= NaN` matches nothing; `!= NaN` matches every non-null row |
| FILT-Q6 | H | E6 | `is(age, Gt, 29.5)`; `is(age, Eq, 30.0)`; `is(age, Eq, 30.5)` | Ages 30 and up; ages equal to 30; none |
| FILT-Q7 | H | E6 | An integer column holding 2^53 and 2^53 + 1, `Eq` and `Gt` against the float 2^53 | Exact: only the first is equal; only the second is greater |
| FILT-Q8 | H | B2 | `joined` before, on and after a date; across the epoch | Correct by day |
| FILT-Q9 | H | E19 | `seen` equal to a date; less than a date | The whole day in the view's zone; instants before that day's start |
| FILT-Q10 | H | B2 | `level` greater than `Low` | Medium and High, by option order |
| FILT-Q11 | H | B2 | `active` equal to true; not equal to true | True rows; false rows; nulls in neither |
| FILT-Q12 | H | E3 | `is(age, Eq, "thirty")`; `is(name, Gt, 5)`; `is(age, Contains, "3")` | The documented refusal or empty result for each; no panic |
| FILT-Q13 | H | E10 | A leaf naming an unknown column, alone and inside `any` | `UnknownColumn`; no partial result |
| FILT-Q14 | H | B2 | Text `name` with less-than and greater-than | Ordered by the same collation as sort |

## 2. Text

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| FILT-Q15 | H | B3 | F-TEXT contains `resume` | `Résumé, resume, RESUME` |
| FILT-Q16 | H | B3 | Contains `RÉSUMÉ` | The same three |
| FILT-Q17 | H | B3 | Contains `strasse`; contains `ß` | Pin what the folding gives for `straße` and `STRASSE`; both directions must agree with search |
| FILT-Q18 | H | B3 | Contains `istanbul`; contains `fi` | Pin the dotted capital and the ligature |
| FILT-Q19 | H | B3 | Starts with `res`; ends with `me`; ends with `É` | The three; the three; the accented one and its folds |
| FILT-Q20 | H | B3 | Contains with the "exact" option on | Only the byte-for-byte match |
| FILT-Q21 | H | E7 | Contains the empty text | Every non-null row, including empty text; not the null |
| FILT-Q22 | H | B4 | Is-empty on `city`; is-null on `city` | Null and empty text; only null. The two-space value is in neither |
| FILT-Q23 | H | E2 | `is(name, Eq, "resume")` against F-TEXT | Per open question 2: all three folds, or only the exact one. The test pins the decision |
| FILT-Q24 | H | E2 | `is(name, Ne, "resume")` | The complement of Q23 among non-null rows |
| FILT-Q25 | H | B3 | Contains a needle longer than any value; a needle of one megabyte | No rows; no panic |
| FILT-Q26 | H | B16 | F-BIG(100,000): count calls to the text matcher for one "contains" | Equal to the number of distinct values, not rows |
| FILT-Q27 | H | B3 | Contains with a needle holding regular-expression characters `.*[` | Treated as plain text |
| FILT-Q28 | H | B3 | ASCII and non-ASCII values with the same needle | The fast path and the folded path give the same answer (property, seeded) |

## 3. Sets and trees

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| FILT-Q29 | H | B5 | `one_of(city, [two values])` | Rows with either |
| FILT-Q30 | H | B5 | `one_of(city, [])` | No rows |
| FILT-Q31 | H | B5 | A set holding a value and the blank entry | The value's rows and the null rows |
| FILT-Q32 | H | B5 | `one_of` with a value not in the data, and with duplicates | The others still match; duplicates change nothing |
| FILT-Q33 | H | E13 | F-BIG: `one_of` with 100,000 values; count passes over rows | One pass |
| FILT-Q34 | H | E18 | `tags` is one of `[a, b]`; has all of `[a, b]` | Any shared choice; both choices |
| FILT-Q35 | H | B6 | `all([])`; `any([])`; no filter | Every row; none; every row |
| FILT-Q36 | H | B1 | `all([a, b])` against `a` then `b` intersected by hand; `any` against the union | Equal |
| FILT-Q37 | H | B1 | `not(not(a))` against `a` | Equal, under whichever null rule is chosen |
| FILT-Q38 | H | E1 | `not(is(age, Gt, 5))` against `is(age, Le, 5)`; look at null rows | Per open question 1: the same set (three-valued) or the nulls added (two-valued). The test pins the decision and B21 states it |
| FILT-Q39 | H | B1 | De Morgan: `not(all([a, b]))` against `any([not(a), not(b)])` | Equal |
| FILT-Q40 | H | E12 | A tree nested to the depth limit, and one past it | First evaluates; second is `Limit`; no stack overflow |
| FILT-Q41 | H | E12 | `all` of 10,000 leaves | Evaluates |
| FILT-Q42 | H | B1 | Property: seeded random trees and tables against a row-at-a-time evaluator written from B21 | The same rows, 1,000 cases |
| FILT-Q43 | H | B1 | Serialize a nested filter and read it back | Equal |

## 4. Search

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| FILT-Q44 | H | B7 | Search a word found in `name` of one row and `city` of another | Both rows |
| FILT-Q45 | H | B7 | Two words, each found in a different column of the same row | That row; rows with only one word are out |
| FILT-Q46 | H | E7 | Empty text; spaces only; a tab | Every row |
| FILT-Q47 | H | E8 | `résumé` typed without accents, in capitals | Found |
| FILT-Q48 | H | B7 | A choice label | Rows with that choice |
| FILT-Q49 | H | E9 | Digits that appear in `age` | Per the decision in E9; pinned |
| FILT-Q50 | H | B8 | Search plus a column filter | The intersection |
| FILT-Q51 | H | B7 | Search restricted to the shown columns, with the match in a hidden column | Not found, or found, as the specification says; pinned |
| FILT-Q52 | H | B7 | Leading and trailing spaces around the word | Ignored |

## 5. Facets

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| FILT-Q53 | H | B10 | Facets of `city` with no filter | Each distinct value with its count; a blank entry with the null count; empty text as its own entry |
| FILT-Q54 | H | B10 | Facets of `city` with a filter on `age` | Counts over rows passing the age filter |
| FILT-Q55 | H | B10 | Facets of `city` with a filter on `city` itself | The same as without it |
| FILT-Q56 | H | B10 | Facets of `city` when its leaf is inside `any` with another column's leaf | The whole tree applies (the leaf is not under a top-level `all`) |
| FILT-Q57 | H | B10 | Range facet of `age` and of `score` | Minimum and maximum over non-null, non-not-a-number values; null when none |
| FILT-Q58 | H | E14 | Facets of a column with more distinct values than the cap | The cap's worth, a truncated flag, and the true distinct count |
| FILT-Q59 | H | B10 | Facet values are sorted | By the column's own order (choices by option order), blank last |
| FILT-Q60 | H | B10 | Sum of facet counts | Equals the rows passing the other filters |

## 6. Pipeline

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| FILT-Q61 | H | B15 | Change the filter twice; count dictionary and rank builds | Zero after the first |
| FILT-Q62 | H | B15 | Change only the sort | The filter stage does not run |
| FILT-Q63 | H | B19 | Group by `level` with a filter that empties one group | That group is absent; aggregates cover passing rows only |
| FILT-Q64 | H | E15, E16 | With a filter on, edit a row to fail it; insert a failing row | Per open question 3 for the edit; the inserted row is not shown and the total grows |
| FILT-Q65 | H | B18 | A source that declares it filters: read the request | The tree, unchanged |
| FILT-Q66 | H | B18 | A source that cannot run "contains" | The engine filters; the result equals the memory executor's |
| FILT-Q67 | H | B20 | Start a filter on F-BIG(1,000,000); request another | Only the second result is delivered |
| FILT-Q68 | H | B17 | "Today" and "this week" at a fixed clock, in two zones and with week starts on Sunday and Monday | Bounds differ as they should; a row at 23:30 UTC falls on different days in different zones |
| FILT-Q69 | H | B21 | The shared-semantics suite against the memory executor and a test source | Both pass |
| FILT-Q70 | H | perf | Bench: numeric predicate, text contains, set of 1,000 values, facets, at one million rows | Within B16; recorded |

## 7. The view

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| FILT-Q71 | V | B7 | Command-F, type a word | The bar opens with focus; rows narrow as typed |
| FILT-Q72 | V | B7 | Escape in the bar | The bar closes; every row is back; focus returns to the grid's active cell |
| FILT-Q73 | V | B7 | Enter in the bar | Focus goes to the first shown row; the search stays applied and visible |
| FILT-Q74 | V | B7 | Open the bar while a cell is being edited with valid, then invalid text | The edit commits first; with invalid text the bar does not open |
| FILT-Q75 | V | B14 | Select rows, search so some are hidden, clear the search | The same rows (by ID) are selected |
| FILT-Q76 | V | B14 | With the active cell on a row that the search hides | The active cell moves to the nearest shown row; it returns to no hidden row |
| FILT-Q77 | V | E17 | Search for text found nowhere | Empty body with a message and a clear action; headers stay; the action restores rows |
| FILT-Q78 | V | B9 | Open a text column's menu; choose "contains", type a value | Rows narrow; the header shows the filter mark |
| FILT-Q79 | V | B9 | Choose an operator and leave the value empty | No rows are hidden |
| FILT-Q80 | V | B9 | A number column's menu: between 10 and 20; then with the bounds swapped | Inclusive range; swapped bounds are corrected or refused, not an empty grid without a reason |
| FILT-Q81 | V | B9, B10 | A checklist menu: untick one value | Its rows go; the other columns' menus show reduced counts |
| FILT-Q82 | V | B9 | Type in the checklist's search, then "select all" | Only the listed values are ticked |
| FILT-Q83 | V | B13 | With two columns filtered, read the status bar | "n of m rows", both columns named, a clear-all action |
| FILT-Q84 | V | E11 | Hide a filtered column | The filter stays; the status bar still names it |
| FILT-Q85 | V | B12 | Find in grid: next, previous, wrap around | The active cell steps through matches; no row is hidden; the count reads "3 of 17" |
| FILT-Q86 | V | B20 | Type ten characters quickly on a large table with a slowed executor | Only the last result is shown; the bar never blocks typing |
| FILT-Q87 | V | perf | Apply a filter, draw | Shapes only for cells new to the viewport |
| FILT-Q88 | V | a11y | Tab through an open menu; operate the checklist with Space and type-ahead | Every control reachable and labelled |

## 8. By hand

| ID | L | Covers | Steps | Expected |
|---|---|---|---|---|
| FILT-Q89 | M | B9 | Use each menu in the light and dark themes and at each density | Legible, aligned to its header, never off screen at the window's edges |
| FILT-Q90 | M | a11y | With a screen reader: search, apply a column filter, clear all | Each result is announced once with its counts |
| FILT-Q91 | M | B20 | Search a ten-million-row table | Typing stays smooth; results arrive without stalls |
| FILT-Q92 | M | B7 | Type with an input method in the search bar | Composition works; the filter applies on commit, not on each stroke |

## Exit criteria

- Every `H` and `V` case is a passing test named by its ID; property tests use fixed seeds; date cases use an injected clock (rule 10).
- Open questions 1 to 3 are decided, written into B21, and the pinned cases updated.
- Bench numbers for Q70 are in `docs/status.md` for main and for the branch.
