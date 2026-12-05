# Isonomic Grid: review findings

The evidence behind [`architecture.md`](architecture.md). Each finding has an ID the plan refers to, where it is in the code, what was observed, and the fix. Reviewed at `44e152e` on 5 December 2026.

**How things were measured.** A four-core Linux virtual machine, release build, one million rows of six columns (integer, float, mostly distinct text, eight-value text, choice, decimal) built with a fixed seed. The numbers come from `cargo run --release -p grid-query --example bench`, from `frames`, and from a scratch program that called the public API of the headless crates; the scratch program is not in the repository. One run each, so read them as sizes, not as benchmarks. Anything not run is marked **not verified**.

## Measured

| What | Time |
|---|---|
| No query (flatten only) | 25 ms |
| Sort by integer / by two keys | 63 ms / 95 ms |
| Sort by mostly distinct text, first time | 445 ms |
| The same sort after one edit that adds a new string | 451 ms |
| The same sort after one edit to another column | 74 ms |
| Numeric filter / text contains / search all columns | 1.7 ms / 20 ms / 16 ms |
| Group by city, count only / with a sum / also sorted inside closed groups | 32 ms / 37 ms / 70 ms |
| Group by city, maximum of a float column / of a text column | 68 ms / 882 ms |
| Set filter (`OneOf`) on integers, 100 / 1,000 / 10,000 values | 0.15 s / 1.5 s / 15 s |
| Set filter on text, 1,000 values | 0.70 s |
| Search in a choice column / in a text column of the same size | 27 ms / 3.8 ms |
| Group by mostly distinct text (906,285 groups), all closed | 405 ms |
| The same with 2,000 groups open | 10.7 s |
| Delete 1,000 rows near the front, one batch | 82.8 s |
| Set 200,000 cells, one batch | 71 ms |
| Fetch 50 rows of one group, cold / warm; the view's own query after it | 63 ms / 3.6 ms / 41 ms |
| Import 200,000 rows by 4 columns; reading the fields alone | 202 ms / 73 ms |

Sizes: `Value` 48 bytes, `ViewRow` 72, `Change` 128, `Edit` 80.

## Correctness

**C1. A refused batch, and an undone delete, move rows.** `MemorySource::revert` puts a deleted row back with `Table::restore`, which appends (`grid-query/src/memory.rs:67`, `grid-core/src/table.rs:172`). `execute` orders by row ID only when there is a sort or a grouping (`grid-query/src/exec.rs:128`). Observed on five rows: delete row 2 and undo, and the unsorted view reads 1, 3, 4, 5, 2; a batch that deletes row 1 and then fails leaves 3, 4, 5, 2, 1. So a refused batch is not "nothing" (rule 8), and with no sort key every row ties, which rule 6 breaks by row ID. Fix: `restore` inserts at the row's place by ID (the table is in ID order unless a restore broke it, so this is a binary search), and `execute` drops the `all_keys` condition as a guard.

**C2. Decimals go through floats.** `compare` falls to `as_f64` for decimals (`grid-core/src/value.rs:101`) and so does the sum (`grid-query/src/aggregate.rs:44`). Observed: 0.1 + 0.2 + 0.3 as decimals sums to `Float(0.6000000000000001)`; 2^53 + 1 and 2^53 compare equal and sort in table order. The specification (B21) says decimals are exact and their sum is exact. Fix: compare by cross-scaled mantissas with overflow checks, sum in `i128` at the widest scale and return a `Decimal`; store decimals as a typed vector (P12).

**C3. Import reads digits with leading zeros as integers.** `infer_type` tries `Int` first and `"00123".parse::<i64>()` succeeds (`grid-formats/src/import.rs:22`, `text.rs:111`). Observed: a column of five-digit codes imports as `Int` and `00001` becomes 1. `"nan"`, `"inf"` and `"1e5"` likewise read as floats. Fix: a field counts toward a numeric type only if formatting the parsed value gives the field back (after trimming); otherwise the column is text.

**C4. Limits in B19 that nothing enforces.**
- *Text painted per cell (2,000 characters).* `cell_text` returns the whole string and the element shapes it (`grid-gpui/src/state.rs:130`, `paint.rs`). A cell may hold 1 MiB. Not run in a window; **not verified** how long such a frame takes.
- *Paste size (64 MiB).* `paste_text` parses the whole clipboard into fields before any check (`grid-gpui/src/edit.rs:193`).
- *Rows copied (1 million, streamed, cancelable).* `copy_text` builds a `String` per cell for the whole range on the main thread with no bound (`edit.rs:176`); select-all on a million rows by twenty columns is twenty million strings.
- *Filter depth (16).* `matching` recurses with no bound (`grid-query/src/filter.rs:120`). A filter built in code or read from a format without a depth limit can exhaust the stack, which is an abort, not an error value (rule 1).
- *Cell size.* `Table::check` measures text and bytes; a `Choices` list is not measured.

**C5. Two logs grow without a byte bound.** `MemorySource::apply` appends every change to `pending` (`memory.rs:175`); the view never calls `changes()`, so each edit's old and new values are kept for the life of the grid. `EditLog` caps steps at 200 but not size (`grid-interact/src/log.rs:47`): two hundred pastes of 200,000 cells is forty million `Change` values at 128 bytes each before their text.

**C6. Hover follows the pointer under overlays.** The element listens for every pointer move in the window and updates the hovered cell without asking whether its own hitbox is the one under the pointer (`grid-gpui/src/element.rs:379`). Over the search bar or an open menu the cell beneath would still tint. **Not verified** in a window.

**C7. A query the source refuses shows an empty grid.** `GridState::result` turns any error into zero rows (`state.rs:97`) and emits nothing, so a saved view that names a deleted column looks like an empty table.

## Performance: the pipeline

**P1. Deleting a row is linear, twice.** `Table::remove` shifts every column and then re-inserts the index entry of every later row (`table.rs:164`). 1,000 deletes near the front of a million rows took 82.8 s. Fix: delete in batches (mark, then compact each column once and rebuild the index once), and replace the hash index with arithmetic while IDs are dense (`row = id - first`), falling back to a sorted lookup after deletes.

**P2. A set filter scans once per value.** `Filter::OneOf` builds one bitmap per value and ORs them (`filter.rs:145`): 15 s for the 10,000 values B19 allows. Fix: one pass. Text: mark the wanted codes in a table over the dictionary, then test `hits[code]`. Integers: sort the wanted values and binary-search, or hash them.

**P3. Expansion is a list searched linearly.** `Expansion::is_open` is `any` over paths (`grid-core/src/query.rs:75`) and runs once per group (`exec.rs:76`): 2,000 open among 906,285 groups took 10.7 s against 0.4 s closed. `toggle_group` copies the list on every click, and every `GridState::result` call compares the whole query, lists included, to the cached one (V3). Fix: the executor builds a hash set of path keys once per run; the cache compares a query fingerprint or a revision number the state bumps, not the query.

**P4. One cache slot, no stages.** `MemorySource` keeps a single `(version, query, result)` (`memory.rs:16`). Any edit, any sort change and any group toggle re-runs filter, search, sort, group and flatten; the specification (B6) says each stage caches and "a changed sort does not re-run the filter". `fetch` rewrites the query to expand everything (`memory.rs:96`), so it evicts the view's slot (the view paid 41 ms again after one fetch), and it walks every result row to find one page (`memory.rs:105`). Fix: the stage cache in the plan (step 2.2).

**P5. One new string re-ranks the dictionary.** `TextColumn::intern` drops the ranks whenever a string not seen before arrives (`grid-core/src/text.rs:90`). Typing a new value into a mostly distinct column that is sorted costs the full 450 ms on the next frame. Fix: keep the sorted order of codes beside the ranks; a new string is placed by binary search over that order (about twenty folded comparisons) and ranks are renumbered in one linear pass, or kept with gaps.

**P6. Minimum and maximum of text compare strings row by row.** `aggregate` builds a `Value` per row and calls `compare`, which folds both sides (`aggregate.rs:22`, `value.rs:98`): 882 ms against 68 ms for a float column. This is also what rule 7 forbids. Fix: take the minimum or maximum rank over codes and look the string up once.

**P7. The flattened result is 72 bytes a row.** `ViewRow::Data` shares an enum with `Group`, whose two vectors set the size (`exec.rs:64`). A million-row result is 72 MB and "no query" spends its 25 ms writing it. The specification says views are index vectors. Fix: `ViewResult { order: Vec<u32>, groups: Vec<GroupSpan> }`, with row IDs read from the table on demand and a lazily built inverse (row to position) for V8.

**P8. Everything runs on the thread that draws.** `GridState::changed` asks for the row count at once, so the pipeline runs inside the event handler. There is nothing to cancel and no progress. `execute` is already a pure function of `&Table` and `&ViewQuery`, which is most of what a background run needs; what is missing is a cheap snapshot (`Table::clone` copies every cell) and a `Send` result (`MemorySource` holds an `Rc`).

**P9. Smaller pipeline costs.** Rows inside closed groups are still sorted by the sort keys (70 ms against 32 ms). Search in a choice column formats the label per row (`filter.rs:181`); matching each label once is seven times faster. The radix sort's class pass reads the keys three more times at random (`radix.rs:56`). A search keystroke re-tests the whole dictionary even when the new text extends the old one.

**P10. `Table::column_index` is a linear search by string** (`table.rs:79`), called per edit and per field pasted: 200,000 edits against 2,000 columns is up to 4 × 10^8 string comparisons. Fix: a map from ID to index, built with the table.

**P11. Import parses each field up to six times and holds three copies.** `infer_type` runs a full pass per candidate type (`import.rs:22`), the rows are collected as `Vec<Vec<String>>` (`import.rs:37`) beside the source text, and each row is pushed through `Table::push` one value at a time. Fix: one pass that narrows a set of candidate types per column, a reader that yields borrowed fields, and a column builder that appends typed vectors in bulk.

**P12. Memory per cell.** `Value` is 48 bytes because `Decimal` holds an `i128`; decimals, multi-choice, JSON and bytes are stored as `Vec<Value>`. Validity is a `Vec<bool>`, a byte per cell, though a bitmap type exists in `grid-query`. The row index is a hash map of every ID. The dictionary never drops a string no row uses.

## Performance: the view

Measured with the `frames` example on the same machine, default backend, 2,944 cells a frame, the grid's share before the renderer:

| | Mean | 99th percentile | Text from the cache |
|---|---|---|---|
| Scrolling three rows a frame | 3.2 to 3.4 ms | 6.3 to 6.9 ms | 97.7% |
| A whole new screen every frame | 3.8 to 4.0 ms | 7.5 to 7.8 ms | 80.3% |
| A screen a frame, back and forth | 2.7 to 3.0 ms | 3.3 to 3.9 ms | 99.8% |

The times are the same at a million rows as at 100,000: nothing in a frame grows with the table. A temporary timing patch, reverted and not in this branch, split the scrolling frame: about 0.35 ms in `prepaint` building the cells, about 2.4 ms in `paint`, all but 0.02 ms of it the bands' text layer, and 0.25 to 0.6 ms outside the element (the view's own render and the library). A frame paints about 15,000 glyphs. On the jump case, finding and shaping lines is about 1.9 ms of the text layer. The patch also counted 600 paints of the element for 300 timed draws: the example draws each step twice and times one.

**V1. Glyphs painted one at a time are most of the frame.** `paint_glyphs` calls the library once per glyph (`grid-gpui/src/paint.rs`), about 15,000 times a frame at roughly 150 ns each: two-thirds of the grid's share, and the part no change to how cells are built can touch. Tried and ruled out: dropping the per-cell content mask (750 cells a frame are wider than their column) changed nothing measurable. What is left: a call in the library that paints a prepared run without a lookup per glyph (a request, once its paint path has been read); not painting glyphs that start past the cell's edge; and the fallback the plan already names, rows kept as retained elements on the faster backend.

**V2. A fixed count of new lines per frame.** `NEW_LINES_PER_FRAME` is 256 (`element.rs:29`). On the Intel Mac a scrollbar drag that shows a new screen each frame takes 7.0 to 7.2 ms against the 6 ms budget, and here the 99th percentile of that case is 7.5 ms or more. Two-thirds of the `frames` table is numbers, almost all distinct, and those are the misses. Fix: make the count a setting; then try building numeric cells from the advances of the face's digits, sign and separators, which needs no shaper if the digits do not kern (**not verified** for the default face).

**V3. Every result lookup compares the whole query.** `is_group`, `row_id` and `cell_text` each call `result()` (`state.rs:97`, `element.rs:240`): about a hundred calls in a scrolling frame and several hundred on a jump. A call costs 11 ns with a plain query, 6.2 µs with 2,000 groups closed and 37.5 µs with 10,000, because the expansion list is compared each time. So a frame gains about 0.6 ms at 2,000 closed groups and several milliseconds at 10,000. Fix: take the result once at the top of `prepaint`; key the cache by a revision number (P3).

**V4. One hash lookup per cell with the standard hasher,** and a `Painted` record with a `String`, two bounds and an optional line per cell (`lines.rs`, `element.rs`). All of `prepaint` is 0.35 ms, so this is worth at most a few tenths of a millisecond. Fix: keep lines by row (one lookup per row, a small vector indexed by column) with an integer hasher written in the view crate.

**V5. The line cache holds kilobytes per line.** `Line` is a shared `ShapedLine` (`lines.rs:29`), "a few kilobytes wide" by the status entry of 26 November, and each of two generations holds at least 4,096 lines, or three screens: tens of megabytes at the budget's size. The grid paints glyphs itself and reads only glyph IDs, positions, the font, ascent, descent and width. Fix: keep a compact run of its own and the full shaped line only for the cell being edited. This is memory, and cache locality for V1; **not measured**.

**V6. Scrolling re-renders the whole view and notifies the host.** `scroll_to` notifies `GridState` (`state.rs:295`); the view observes it, so each scrolled frame rebuilds the outer element with its 46 action listeners, two scrollbars and the menu, and every other observer of the state runs too. The part outside the element is 0.25 to 0.6 ms, which bounds the gain inside the grid; what a host does on each notification is not bounded. Fix: hold the scroll position where only the element reads it.

**V7. Selection is tested per cell against every range** (`element.rs:289`) and filled with one quad per selected cell. Fix: intersect each range with the visible bands once and fill one quad per intersection.

**V8. Every change scans the result for the selection's rows** (`held.rs:67`), up to all of it, and `show_all_columns` repeats that once per hidden column. Fix: the inverse index of P7; batch column changes.

**V9. Copy is unbounded and synchronous** (C4).

## Contracts

**A1. The view is bound to the memory source.** `GridState` owns a `MemorySource` (`state.rs:38`), reads `Table` cells by position and uses `MemorySource::view`, which is not in `DataSource`. Only the edit log goes through the trait. A windowed source cannot be put behind this view, and the view reaches around the query (rule 5) for every cell it draws.

**A2. `DataSource` is not yet the contract in B5.** It is synchronous, `fetch` takes `&mut self`, it is not `Send`, `schema` borrows from the source, `Capabilities` is never read, and `PageRequest::After` names a row ID where a SQL source needs the row's sort key.

**A3. Two lists of columns.** `ViewQuery::columns` is the projection for `fetch` and the scope of the search; the view keeps its own list and never sets the query's, so hidden columns are searched. There is no serializable `GridViewState` (B11).

**A4. Events say that something changed, not what.** `GridEvent::Changed` covers an edit, a sort and a search; there is no event for the query or for scrolling, and no payload to persist from.

**A5. Selection lives in two halves.** `grid-interact` holds positions; `grid-gpui/src/held.rs` re-keys them by ID after each change. `RowSelection` and `ScrollAnchor` are written and unused. The scroll position is a pixel offset, so a change of row height (density, zoom) changes which row is at the top.

**A6. Layout has no zones and no spans.** `Hit` is header, cell or outside; the view finds a column edge with two more hit tests per pointer move, and a group row is widened by hand in the element.

**A7. Column types are a closed enum.** Format and parse are functions in `grid-formats` that match on `ColumnType`; alignment is decided in `GridState::is_numeric`. The registry B4 describes (format, parse, compare, operators, aggregates, painter, editor per type) has no seam to grow from.

**A8. `Axis::set_size` on a uniform axis allocates per item** (`grid-layout/src/axis.rs:160`). Nothing calls it for rows today. One resized row in a hundred million would allocate over a gigabyte (rule 9).

**A9. Checks the specification names that do not exist.** No model test against a naive executor on random queries; no property tests or fuzz targets; no counter for pipeline stages re-run; the bench prints and compares nothing; `cargo xtask pins` and `report` are absent; the headless crates are not built for WebAssembly in CI. B19 has no test per limit.

**A10. Rule drift in the view.** `prepaint` writes the scroll position into the state (`element.rs:190`), against "paint reads, never writes". `HAIRLINE` and `CARET` are raw pixel sizes (`element.rs:24`), against "tokens only". Menu and group-row text is fixed English.
