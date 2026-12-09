# Status

Newest first.

## 2026-12-09: accessibility types by the library's own names

- **The component library** moves to 762f29a (its repository is now `isonomic-ui-kit`), which names the accessibility node types under `isonomic_ui::a11y` (G10). The grid's accessibility code (`a11y.rs`, `element.rs`, `view.rs`) takes the node, rectangle, sort direction, role, subtree builder and synthetic node from there, by name, and no longer names the crate underneath.
- **Tests.** No behaviour changes; the accessibility tests pass as before.

## 2026-12-09: a header of several levels

- **The view** (`grid-gpui`, `header_groups.rs`, `element.rs`, `painted.rs`). `GridState::set_column_groups(levels)` draws levels of `ColumnGroup`s above the titles, the outermost first: the header grows a row per level, and every place that reads the header's height (hit tests, scrolling, overlays, the cells) follows. Each level is drawn as spans over the shown columns its groups hold, one per stretch of neighbouring columns in the same band, so a group whose columns are moved apart is drawn in pieces; a column no group holds has none. Titles and spans are built by one `Painted::header`. `GridView::drawn_column_groups` says what the last frame drew.
- **A pivot's header** (`pivot_table.rs`). `PivotTable::grouped()` gives the table titled by its innermost keys (by figure, with several figures) and the levels of its outer keys from `PivotResult::header`, "Total" over subtotals and the grand total; `GridState::from_pivot(&pivot, cx)` makes a grid of it.
- **Accessibility.** The titles' bounds are their own row under the groups; the groups themselves are not given yet.
- **Tests.** `crates/grid-gpui/tests/header_groups.rs` (4): a group takes a row of the header and spans its columns, with the cells a row lower; a moved column splits its group's span; a pivot shows its outer keys above its innermost titles, with its figures in place; a title's point is in its own row under two levels of groups. `pivot_table.rs`: a source's pivot whose header is deeper than its fields is refused. A press on a span acts as one on the title under it; spans are not given to assistive technology yet.

## 2026-12-09: 1.0.0-rc.5

- The workspace is at version `1.0.0-rc.5`; `CHANGELOG.md` says what changed since 1.0.0-rc.4.

## 2026-12-09: a pivot over a paged source

- **The contract** (`grid-core`). `Capabilities::pivot`; `SourceRequest::Pivot(query)` and `SourceReply::Pivot(Result<PivotResult, SourceError>)`; `DataSource::pivot`, `Unsupported` by default, answered by `MemorySource` and passed on by `Immediate` and `DelayedSource`. The pivot's result types move to `grid-core`, so a source can answer with them; `grid-query` still names them.
- **The window** (`grid-query`, `paged/asks.rs`). `ask_pivot(query)` sends the request and the answer comes in `Polled::answers` as `Answer::Pivot`; refused at once without the capability, for a query with no pivot, or for a stage of its query the source does not run. A reply of another kind fails it, as for the other asks. `set_query` refuses a pivot: it is asked whole, never fetched as rows; `MAX_PIVOT_CELLS` bounds it.
- **The view** (`grid-gpui`, `pivot_ask.rs`). `GridState::pivot_table_with(query, cx, done)`: a `PivotTable` at once over a table, over a paged source when it answers (`PivotTable::from_result` lays out a source's answer over its columns). A newer pivot takes the place of one waiting, which gets an error. An answer of another shape than asked (cells or totals not one per column, a figure or a path past the spec) is refused, never indexed.
- **Tests.** `crates/grid-query/tests/paged_pivot.rs` (3): the source answers the pivot the table gives; refused without the capability, as rows, and with no pivot; the pivot's own refusal comes back as its answer. `crates/grid-gpui/tests/pivot_table.rs`: a paged source is asked for the pivot and gives the same table.

## 2026-12-09: rows that hold their cells; the library's menu from the keyboard

- **The component library** moves to b63c64c, which brings synthetic accessibility nodes that hold nodes (G6), a synthetic node named as the active descendant (G7) and a context menu opened from code (G8).
- **Accessibility** (`grid-gpui`, `a11y.rs`). The grid node holds one row node per row in view, the titles first (row index 0), each holding its titles or cells keyed by column, with the row's bounds and, for a group row, whether it is open; the active cell is named the active descendant through the library, which takes effect once the drawn element holds focus (the frame does today, and still says the active cell as its value); a tree row's openness is on its row too. Before, titles and cells were leaves straight under the grid.
- **Keyboard** (`menu.rs`, `view.rs`). Shift+F10 and the Menu key open the menu the secondary click opens, through `ContextMenuHandle::open_at` under the active cell (at the grid's corner with no row to show); the grid's own copy of the menu is gone. That menu stays open when the host moves focus in code, as before the grid's copy closed it; the test of that case is ignored until the library can close a menu from code (request G11).
- **Tests.** `crates/grid-gpui/tests/accessibility.rs` still passes on the new menu (opening, choosing an entry, an entry that opens a panel, a view with no rows, the window going to the back); the host-moves-focus test is ignored with G11. The tree assistive technology is given cannot be read in test windows yet (G9).

## 2026-12-09: a pivot shown in a grid

- **The view** (`grid-gpui`, `pivot_table.rs`). `PivotTable::new(table, query)` lays a pivot out as a read-only table for a `GridState`: the keys down the side in their own columns, one column per column made, titled by its keys ("(empty)", "Total") and, with several figures, by the figure ("Sum of Amount"); counts are whole numbers, other figures keep the format (and choices) of the column they read; a last row of totals. `drill_through(row, column)` gives the flat query behind a cell, none on a column of keys.
- **Tests.** `crates/grid-gpui/tests/pivot_table.rs` (5): a largest choice shown by its label and an average keeping the amount's format; columns of keys then one per column made, read-only, with the right figures and totals; several figures named, counts whole; a cell drilling through to its rows, the grand total to every row; the pivot shown in a grid, read-only.
- Not yet: a header of several levels with spans, and row groups that open and close in the grid; a pivot over a paged source.

## 2026-12-09: pivot, headless

- **The contract** (`grid-core`, `pivot.rs`). `ViewQuery::pivot: Option<PivotSpec>` (fields down the side and across the top, figures, totals), `PivotColumn` with a stable `id`, the limits, and `ViewQuery::drill_through`, which gives the flat query behind a cell. Saved views read without it.
- **The executor** (`grid-query`, `pivot.rs`). One pass groups the rows kept by each field (by sort key, so text by dictionary rank), each parent's groups are sorted once, the columns and rows are laid out in key order, rows by the expansion, and each cell's rows are gathered once per row shown and handed to the shared aggregates: no figure is made of other figures. Refusals: a grouping or a tree with it, no figure, a column twice or not there, and the limits (refused, not cut). `execute` refuses a pivot query.
- **Tests.** `crates/grid-query/tests/pivot.rs` (12): a small pivot by hand; every figure, subtotal and total equal to the aggregate over its drill-through query's rows (null keys, text differing by case and accent, averages and distinct counts), and again with two fields across, their subtotals and float keys with not-a-number and both zeros (shown as zero, whichever row comes first); 80,000 row groups laid out in time, and columns past the limit refused before they are laid out; keys in the column's order with nulls last either way; filter first; a closed row group; header spans with subtotals; refusals; too many columns refused; an empty table; stable column IDs and a spec read back.
- **Pipeline.** `bench` (1,000,000 rows, release, this machine): a pivot with one field each way (8 rows, 11 columns, a float sum) 137 ms, against a 250 ms budget; the flat cases are unchanged (no query 28 ms, group by city 56 ms).
- **Code and specification.** `docs/spec/pivot.md` is new and says what is built; B10 in `view.md` keeps what a pivot is for.

Earlier entries: [`status-2026-12-09-5.md`](status-2026-12-09-5.md), [`status-2026-12-09-4.md`](status-2026-12-09-4.md), [`status-2026-12-09-3.md`](status-2026-12-09-3.md), [`status-2026-12-09-2.md`](status-2026-12-09-2.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08-4.md`](status-2026-12-08-4.md), [`status-2026-12-08-3.md`](status-2026-12-08-3.md), [`status-2026-12-08-2.md`](status-2026-12-08-2.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-06.md`](status-2026-12-06.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-25.md`](status-2026-11-25.md).
