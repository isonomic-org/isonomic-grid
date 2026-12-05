# Isonomic Grid: architecture review and optimization plan

Reviewed at `44e152e` on 5 December 2026: the working rules, the specification, the status, and every source file of the eight workspace members (about 6,200 lines of source and 2,900 of tests and examples). The evidence for each finding, with file and line and what was measured, is in [`findings.md`](findings.md); issues written to be filed as they stand are in [`issues.md`](issues.md). IDs such as P1 and C3 refer to the findings.

**In one paragraph.** The headless half is small, clear and correct on the paths the tests cover, and the common operations are well inside their budgets at a million rows: a sort in 63 ms, a filter in 2 ms, a grouped sum in 37 ms. The paint path met its frame budget on the test machine by sharing shaped lines and painting a band's text in one layer. What is weak is everything around the single happy path: the pipeline is one function run from scratch on the drawing thread behind a one-slot cache; several operations are linear or quadratic where the specification's own limits make that hurt (a 10,000-value set filter takes 15 s, a thousand deletes 83 s, two thousand open groups 10.7 s); the view is wired to the in-memory source rather than to the source contract; and a handful of the specification's semantics and limits are not yet true (decimals, row order after a refused batch, import of codes with leading zeros, paste and copy sizes).

## 1. Current architecture

### Crates

| Crate | Lines | What it holds | Depends on |
|---|---|---|---|
| `grid-core` | 950 | `Value`, `ColumnType`, `Column` (typed vectors with validity), `TextColumn` (dictionary, codes, cached ranks), `Table` (columns, row IDs, ID index, version), `ViewQuery`, `Filter`, `Expansion`, the `DataSource` trait with `Edit`, `Change`, `Page` | `serde` |
| `grid-query` | 840 | `execute`: filter and search to a `Bitmap`, sort keys, a stable byte-wise radix sort, grouping by key runs, aggregates, flatten to `ViewRow`s. `MemorySource`: a table, a one-slot result cache, all-or-nothing `apply` | core |
| `grid-layout` | 480 | `Axis` (uniform by arithmetic, variable by a prefix-sum tree), `GridLayout` with pins giving three bands per axis, hit test, `cell_rect`, `reveal`, `ScrollScale` | nothing |
| `grid-interact` | 500 | `Selection` (active cell and ranges, by position), `Move`, `RowSelection` (by ID), `EditLog` (undo by inverse edits through the source), `LineEdit` | core |
| `grid-formats` | 430 | Delimited read and write, `parse_value` and `format_value` per column type, calendar arithmetic, import with type inference, paste to edits | core |
| `grid-gpui` | 3,000 | `GridState` (source, query, shown columns and widths, selection, editing, edit log, scroll, pins), `GridView` (actions, pointer, menu, search bar, scrollbars), `GridElement` (prepaint builds the visible cells, paint draws bands), `LineCache` | all above, `ui` |
| `ui` | 8 | The component library at one pinned revision | the library |
| `xtask` | 100 | `deps` (allow-list for headless crates) and `sizes` | `serde_json` |

The dependency rules hold: the headless crates name no UI framework, only `ui` names the library, and `grid-layout` depends on nothing at all.

### A query

`GridState::result` calls `MemorySource::view(&query)`. If the table's version and the whole query equal the cached pair, the cached `Rc<ViewResult>` comes back. Otherwise `execute` runs start to finish:

1. **Filter and search.** Each leaf predicate makes a `Bitmap`; `All`, `Any` and `Not` combine them by words. Text predicates and the search test each distinct string of the dictionary once, then map rows through their codes.
2. **Keys.** For each grouping and sort column, one `(class, u64)` key per matched row: integers and floats by an order-preserving bit pattern, text by the dictionary's cached rank, nulls and not-a-number as classes that stay last in both directions.
3. **Sort.** Least significant key first, one stable radix pass per key over `(u64, u32)` pairs, skipping bytes on which all keys agree. Ties end in row-ID order.
4. **Group, aggregate, flatten.** Groups are runs of equal keys in the sorted order. `emit` walks the levels, computes each group's aggregates over its slice of rows and writes a `ViewRow` per group and per data row of every open group.

### A frame

`GridView::render` builds one `GridElement` inside a wrapper that carries the actions, the two scrollbars and the context menu. In `prepaint` the element builds a `GridLayout` (uniform rows, variable columns), asks it for the three row bands and three column bands, and makes one `Painted` record per visible cell, pinned cells after scrolling ones. A data cell whose shaped line is still kept by `(RowId, column)` for this version of the table is not read at all; otherwise its text is formatted from the table. In `paint`, each band's backgrounds go first, then all its text into one layer, glyph by glyph; a line not seen before is looked up by its text in a two-generation cache and shaped only if the frame has budget left (256 new lines), otherwise the cell stays empty and another frame is requested. Row rules, the active cell's outline and the input handler follow.

### An edit

Typing starts a `LineEdit` in the active cell. Commit parses the text for the column's type and sends one `Edit::SetCell` through `EditLog::apply` to `DataSource::apply`. `MemorySource` applies a batch in order and reverts what it did if one edit fails. The log keeps the returned `Change`s; undo inverts them into edits and applies those through the same source. Every success bumps the table's version, which invalidates the result cache and the per-cell lines; `GridState::changed` then recomputes the result and puts the selection back on the row and column IDs it was on.

### What is sound and should stay

- The query is plain data and `execute` is a pure function of a table and a query. Both make the background and stage-cache work below mechanical rather than a redesign.
- Dictionary-encoded text with ranks: sorting, grouping and text filters never touch a string per row.
- Null and not-a-number as key classes, and stability for ties, give the shared semantics by construction rather than by special cases.
- Layout is arithmetic over two axes with 64-bit offsets, and knows nothing of the data or the toolkit.
- Undo as inverse edits through the source works unchanged against any source.
- One element, text cached by content and by cell, a bounded number of new lines per frame.

## 2. Weaknesses

### Where code and specification disagree

None of these is fixed by this review; each is in the plan, and the pull request that takes one should fix the code or the specification and say which.

| Specification or rule | Code today | Finding |
|---|---|---|
| Edits are all or nothing (rule 8) | A refused batch that held a delete moves that row to the end | C1 |
| Ties break by row ID (rule 6) | With no sort key, order is the table's, which a restore changes | C1 |
| Decimals are exact; their sum is exact (B21) | Compared and summed as 64-bit floats | C2 |
| Rows are never compared by collating strings (rule 7) | Minimum and maximum of a text column fold and compare per row | P6 |
| Every limit in B19 is enforced | Painted text, paste size, rows copied and filter depth are not | C4 |
| Views are index vectors over rows (B4) | 72 bytes per result row | P7 |
| Each stage caches; a changed sort does not re-run the filter (B6) | One slot; everything re-runs | P4 |
| The main thread never sorts, filters, groups or parses (B2.5) | All of it runs in the event handler | P8 |
| Paint reads, never writes (B2.6) | `prepaint` writes the scroll position | A10 |
| Position is (anchor row, offset) (B2.7) | A 64-bit pixel offset; `ScrollAnchor` is unused | A5 |
| Anything a view asks of its data fits in `ViewQuery` (rule 5) | The view reads `Table` cells by position | A1 |

### Correctness

Rows move after a refused batch or an undone delete (C1). Decimals lose exactness (C2). Import turns `00123` into 123 (C3). Four limits are unenforced, one of which can exhaust the stack (C4). The source's change list and the edit log grow without a byte bound (C5). A query the source refuses shows as an empty grid with no event (C7).

### Performance

Measured at a million rows; the table is in `findings.md`.

| Operation | Now | Cause | After the fix |
|---|---|---|---|
| Delete 1,000 rows | 83 s | Index rebuilt per delete (P1) | One compaction: tens of ms |
| Set filter, 10,000 values | 15 s | One scan per value (P2) | One scan: under 10 ms |
| 2,000 open groups of 906,000 | 10.7 s | List searched per group (P3) | About the closed time, 0.4 s |
| Maximum of a text column | 882 ms | Strings compared per row (P6) | About 40 ms |
| Sort by text after one new string | 451 ms | Whole dictionary re-ranked (P5) | About 60 ms |
| Any edit under a sort | 74 ms | Full re-run (P4) | A few ms incremental |
| A group toggle | Full re-run | One slot keyed by the whole query (P4) | Flatten only |
| Flat result of 1M rows | 72 MB, 25 ms | 72-byte rows (P7) | 4 MB, about 2 ms |

"After" figures are estimates from comparable operations already measured (a float maximum, a later text sort, a closed grouping), not runs of fixed code.

In the view, `frames` at 2,944 cells takes 3.2 to 3.4 ms a frame while scrolling here, the same at a million rows as at 100,000. About two-thirds of that is painting some 15,000 glyphs one call at a time (V1); building the cells is a tenth. A jump to unseen rows shapes a fixed 256 new lines whatever the machine, which is the case over budget on the Intel Mac (V2). Each result lookup compares the whole query, so a long list of closed groups adds up to milliseconds a frame (V3). The smaller costs are a hash per cell (V4), kilobytes per cached line (V5), and a full re-render and a notification to every observer on each scroll step (V6).

### Contracts and API

The view cannot show any source but the in-memory one (A1), and the source trait is not yet the asynchronous, windowed contract the specification describes (A2). The query's column list and the view's column list are separate (A3). Events carry no detail (A4). Selection by ID is split between two crates, and two finished types are unused (A5). Layout lacks zones and spans (A6). Column types are a closed enum with behavior spread over three crates (A7). Several checks the specification relies on do not exist (A9).

## 3. Plan

Ordered by what it protects first: wrong results, then operations that stall, then the structure the next milestones need. Each step is one branch and pull request, comes with a test, and where it touches the pipeline with numbers from the bench. Sizes: S is under a day, M a few days, L a week or more.

### Stage 0: make it measurable (first, so the rest can show its numbers)

| | Step | Size |
|---|---|---|
| 0.1 | Add the missing cases to `examples/bench.rs`: set filter at 100 / 1,000 / 10,000 values, delete a batch, many open groups, text minimum and maximum, sort after an edit, fetch a page. Print one line per case in a fixed format. | S |
| 0.2 | A model test: a naive executor (sort with `compare`, filter row by row) in `grid-query/tests`, checked against `execute` on tables and queries from a fixed-seed generator. This is the net under every step below. | M |
| 0.3 | A stage counter on the source (filters run, sorts run, flattens run) that tests can read, as B16 asks, so cache steps are proved by counts and not by time. | S |

### Stage 1: correctness (each small, independent)

| | Step | Findings | Size |
|---|---|---|---|
| 1.1 | `Table::restore` puts a row back at its place by ID; `execute` always starts from ID order. Test: a refused batch leaves `row_ids()` unchanged; delete then undo leaves the unsorted view unchanged. | C1 | S |
| 1.2 | Exact decimals: comparison by scaled mantissas, sum in `i128`, a typed decimal column. Test: the two cases in C2. | C2, P12 | M |
| 1.3 | Import infers a numeric type only when the field round-trips. Test: codes with leading zeros stay text. | C3 | S |
| 1.4 | Enforce the four limits: cut painted text at 2,000 characters before shaping; check the clipboard's byte length before parsing; bound copy by cells and refuse past it with `GridEvent::Refused`; reject a filter deeper than 16 with `SourceError::Limit` before evaluating. One test per limit. | C4 | M |
| 1.5 | Drain `changes()` after each apply in `GridState`; give `EditLog` a byte budget beside its step count. | C5 | S |
| 1.6 | Surface a refused query as `GridEvent::Refused` and keep the last good rows. | C7 | S |

### Stage 2: the pipeline

| | Step | Findings | Size |
|---|---|---|---|
| 2.1 | The cheap algorithmic fixes, one pull request each: one-pass set filter; a path set for expansion; text minimum and maximum by rank; choice search by label table; `column_index` by map; batch delete with one compaction. | P1, P2, P3, P6, P9, P10 | S each |
| 2.2 | Split `execute` into stages with their own cache keys: *matched* (filter, search, table version) to a bitmap; *ordered* (matched, group columns, sort keys) to a `Vec<u32>` and group spans; *aggregated* (ordered, aggregates); *flattened* (ordered, expansion). A group toggle re-runs only the last; a sort change keeps the bitmap. Proved by the counter of 0.3. | P4 | L |
| 2.3 | Compact results: `order: Vec<u32>` plus group spans instead of a `ViewRow` per row; the view asks for a window of rows. Add the lazily built inverse (row to position). | P7, V8 | M |
| 2.4 | Incremental ranks: place a new string by binary search in the kept order instead of dropping the ranks. | P5 | M |
| 2.5 | Incremental maintenance for single-cell edits: if the edited column is in no key, filter or aggregate, keep every stage; if it is only a sort key, remove and re-insert the one row. Everything else falls back to 2.2. | P4 | M |
| 2.6 | Cheap snapshots and background runs: columns behind shared pointers copied on write, so a snapshot is one pointer per column; the result `Send`; `GridState` starts a run on the background executor with a generation number, keeps the old rows on screen, and drops a result whose generation is stale. Progress after 200 ms. Tests drive the executor by hand, with no timers. | P8 | L |
| 2.7 | Import in one pass: candidate-type sets per column, borrowed fields, bulk column append. | P11 | M |

Step 2.1 alone removes every multi-second case in the table above. Steps 2.2 and 2.3 are the ones that change shapes other code depends on, so 2.3 should land before stage 4 builds on the result type.

### Stage 3: the frame

Each step is measured with `frames` on both backends, before and after, and on the Intel Mac before it is called done. The order follows where the time is.

| | Step | Findings | Size |
|---|---|---|---|
| 3.1 | Give `frames` counters for glyphs painted and the split between `prepaint` and `paint`, and one draw per step. | V1 | S |
| 3.2 | Take the result once per `prepaint`; read rows, IDs and group flags from it directly. | V3 | S |
| 3.3 | Glyphs: skip those that start past the cell's edge, and count what that saves. Read the library's glyph paint path; if a prepared run can be painted without a lookup per glyph, write the request in `docs/requests.md`. It is a request, not an edit made from here. | V1 | M |
| 3.4 | Make the new-lines budget a setting, then try numeric cells from kept digit advances. Keep it only if the screenshot frames match to the pixel. | V2 | M |
| 3.5 | A compact cached line (glyph run and four metrics) in place of the shared shaped line. | V5 | M |
| 3.6 | Lines kept by row with an integer hasher; selection as band-range intersections, one quad per visible piece. | V4, V7 | S |
| 3.7 | Move the scroll position out of what `GridView::render` observes, so a scroll step redraws the element only. | V6 | M |
| 3.8 | Build the semantic shadow (B15) and measure it, since the budget is written with it on. | | L |

### Stage 4: contracts (before windowed sources, M5)

| | Step | Findings | Size |
|---|---|---|---|
| 4.1 | `GridState` over a `DataSource`, not `MemorySource`: the view asks for windows of rows and their values and never touches `Table`. `MemorySource` answers windows from the compact result of 2.3. | A1 | L |
| 4.2 | Bring the trait to B5: shared access for `fetch`, `Send`, results as futures, seek paging by row key, `Capabilities` actually consulted. Say in the same pull request that B5's synchronous note is retired. | A2 | L |
| 4.3 | `GridViewState` (B11): shown columns, widths, pins, the query, selection and anchor as one serializable value; `ViewQuery::columns` set from it; events that say what changed. | A3, A4 | M |
| 4.4 | Selection by ID in `grid-interact` (corner keys, `RowSelection` for whole rows), and the scroll position as a `ScrollAnchor`. `held.rs` shrinks to a call. | A5 | M |
| 4.5 | Zones and spans in `grid-layout`: `Hit` gains resize edge and group toggle; a full-width row is a layout entry. | A6 | M |
| 4.6 | A column-type table in `grid-core` (format, parse, compare, alignment, supported operators and aggregates per type) that `grid-formats` and the view read, as the seam for B4's registry. | A7 | M |
| 4.7 | `Axis`: sparse overrides over a uniform base, so one changed size costs one entry. | A8 | S |

### Order and dependencies

```
0.1 0.2 0.3 ──► 1.x (any order) ──► 2.1 ──► 2.2 ──► 2.3 ──► 2.5
                                              │       └────► 4.1 ──► 4.2
                                              └────► 2.6
Stage 3 is independent of the pipeline; 4.3 to 4.7 are independent of each other.
```

Recommended first six pull requests, in order: 0.1, 1.1, 2.1 (batch delete), 2.1 (set filter), 2.1 (expansion set), 1.3. They are all small, each has a number or a failing test today, and together they remove the worst stalls and the two wrong results a user would meet first.

### Risks

| Risk | Mitigation |
|---|---|
| Stage caches return a stale stage | The model test (0.2) runs random edits between random queries; the counter (0.3) proves what re-ran. |
| The compact result changes every caller at once | Land it behind the existing `ViewResult` accessors first, then move callers, then remove `ViewRow`. |
| Background runs make tests timing-dependent | Runs are driven by the test executor; the generation check is tested by completing runs out of order. |
| Digit-advance shaping differs from the shaper by a pixel | Keep it only if the screenshot frames match exactly; otherwise the setting in 3.4 is the whole step. |
| Steps 3.3 and 3.7 need something the library does not offer | Each becomes an entry in `docs/requests.md`. |

## 4. What this review did not do

- The view was timed with `frames` and a temporary timing patch on one Linux machine, without a profiler. V4 to V7 are bounded by those timings, not measured one by one. C6 and the cost of a 1 MiB cell in C4 are not verified in a window.
- Nothing was run on the Intel Mac or on the faster backend.
- The component library's source was not read; statements about what it offers come from this repository's own comments and status entries.
- No code was changed, so no finding is fixed and every "after" figure is an estimate.
