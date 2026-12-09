# Status

Newest first.

## 2026-12-09: the headless pivot orders its rows by a figure

- **The contract** (`grid-core`). `PivotSpec::row_order: Option<PivotOrder>` (`PivotOrder { column: PivotColumn, direction }`): the row groups under each parent ordered by their figure in that column, nulls last and not-a-number after numbers either way, ties in key order; a column the pivot does not make leaves key order. A spec without it reads as before (serde default). Breaking: a `PivotSpec` written field by field names `row_order` or ends in `..Default::default()`.
- **The executor** (`grid-query`, `pivot.rs`). Siblings are ordered as they are laid out, each group's figure worked out from its rows with the shared aggregates, so a host without the grid (or a paged source answering with `MemorySource`) gets the grid's order. Ordering by the smallest or largest of a text, bytes, document or custom column is refused (`Unsupported`), since rows are never ordered by collating text (`PivotSpec::can_order_by` says which columns can). The number of rows is checked against the cell limit before any figure is worked out for the order.
- **The view** (`pivot_rows.rs`). A grid on a pivot with an order shows sorted by that column, its title with the arrow; `pivot_query()` puts the grid's order by a figure into `row_order`, and leaves none once the grid sorts by nothing, first by a key, or by a figure the pivot cannot order by. `DataSource::pivot` says a source answers in the spec's order.
- **Pipeline.** `bench` (1,000,000 rows, release, this machine): the pivot with one field each way 143 ms (138 to 143 between runs), and with its rows ordered by the grand total 151 ms, against a 250 ms budget; no query 32 ms, group by city 54 ms.
- **Tests.** `crates/grid-query/tests/pivot_order.rs` (7): groups under each parent follow the grand total either way, ties in key order, every row keeping its figures; an empty figure last either way; a figure of only skipped values (not-a-number, null) empty and last; a column the pivot does not make leaves key order; the smallest text refused; an order read back and a spec without one still read; the largest document, custom value, bytes or text not orderable, a count of them orderable. `crates/grid-gpui/tests/pivot_order.rs`: a pivot ordered by a figure shows sorted with the arrow, and the grid's order goes into and out of `pivot_query`; once the grid sorts first by a key, or by the first city's name, the pivot's query orders by keys.

## 2026-12-09: one copy of the component library in a host

- **Docs** (`INTEGRATION.md`). A new section gives the stanzas a host needs to build one copy of the component library: the library named by its current address at the grid's revision, and a patch of its earlier address to the same revision while any dependency still names it; for another revision or a checkout of one's own, both addresses patched to that one place (a patch cannot point an address at itself).
- **Check** (`qa/host/`). A host as small as it gets, with a dependency still naming the earlier address; `qa/host/check.sh` checks its revision is the grid's and that `cargo tree` shows one copy of the library. CI's headless job runs it.

## 2026-12-09: 1.0.0-rc.7

- The workspace is at version `1.0.0-rc.7`; `CHANGELOG.md` says what changed since 1.0.0-rc.6. The sections for 1.0.0-rc.3 and 1.0.0-rc.4 move to `docs/changelog-1.0.0-rc.4.md`, to stay under the size limit.

## 2026-12-09: a pivot's saved view restored over the pivot laid out again

- **The view** (`view_state.rs`, `pivot_rows.rs`). On a grid on a pivot, `view_state()` saves the open row groups by their keys (as `pivot_expanded` gives them) rather than by row IDs, and `set_view_state` reads them back by keys, so a saved view restores over the pivot laid out again after the data changed. Columns (figures by their stable `PivotColumn::id`, keys by level), widths, pins and the order by a figure come back as saved. `GridState::pivot_query()` gives the pivot's query with the grid's expansion by keys: the host saves it with the view, lays the pivot out again from it (`PivotTable::new`, `GridState::from_pivot`) and restores the view over it. The active cell is still held by row ID: over a pivot laid out again it may name another row. A view of a grid on a pivot saved before this held its groups by row ID; it is read by keys, so its groups open. A grid flattened from its tree saves and restores its own expansion untouched.
- **Tests.** `crates/grid-gpui/tests/pivot_saved.rs` (3): a closed group, an order by a figure, a moved, widened and hidden column all survive the pivot laid out again over changed data whose rows have other IDs, and saving again gives the same view; a saved view with every group closed restores closed; a grid flattened and grouped keeps its own expansion and the pivot query keeps the pivot's.

## 2026-12-09: a pivot's rows ordered by a figure

- **The view** (`pivot_rows.rs`, `pivot_table.rs`). On a grid on a pivot, a press on a figure's title (or a sort from the menu) orders the row groups under each parent by that figure, as a tree's siblings are sorted: nulls last either way, ties in key order. `PivotTable::grouped` adds a second hidden column, `PIVOT_TOTALS`, true on the row of totals, and a grid on the pivot sorts by it first, so that row stays last. `GridState::pivot_order()` gives the figure's `PivotColumn` and the direction, `None` with no sort or a sort by keys alone. A sort the host sets (`set_query`) or a saved view restores keeps the totals last too.
- **Tests.** `crates/grid-gpui/tests/pivot_order.rs` (3): presses on a figure's title order the groups under each parent up, down and back to key order, an empty figure last, the totals last, and `pivot_order` follows; a sort from the menu, one the host sets and one a saved view restores keep the totals last, the title shows its arrow, and a sort by a key gives no figure order.

## 2026-12-09: drill-through from a pivot's figure

- **The view** (`pivot_rows.rs`, `edit.rs`). On a grid on a pivot, opening a figure (Enter, F2 or a double click; typing still does nothing on a read-only cell) emits `GridEvent::DrillThrough` with a `DrillThrough`: the keys of the figure's row group (none on the row of totals), its `PivotColumn` (keys across the top and which figure), and the flat query whose rows make it (`ViewQuery::drill_through`: the pivot's filter and search with a test per key). `GridState::drill_through(row, column)` gives the same for any figure shown; `None` on a column of keys or a grid not on a pivot.
- **Changed.** `GridEvent` is no longer `Eq` (it is still `PartialEq`), since the drill-through carries values.
- **Tests.** `crates/grid-gpui/tests/pivot_drill.rs` (5): Enter on a figure gives its keys and a query whose rows are exactly the figure's, and opens no editor; a double click on the grand total gives every row the pivot's filter keeps; keys columns and typing do not drill; a grid not on a pivot never drills and still edits; a grid sorted by a figure and a closed group drill by their own keys.

## 2026-12-09: a paged pivot asked again past the cell limit, tested

- **Tests.** `crates/grid-gpui/tests/pivot_paged.rs` (3): past the cell limit a paged source is asked for every row group, then again for the groups the query's expansion shows, and `done` runs once with the same pivot the table gives; a query with every group open is refused at the limit after one ask; a newer pivot asked while the second ask waits takes its place, the older `done` getting the error once. No code changes.

## 2026-12-09: each grid's menu trigger has its own ID

- **The view** (`view.rs`). The element the cell and column menu hangs from takes the view's own ID, as the component library asks of every menu trigger: the menu's state is held by that ID, so it stays apart from another grid's even where the grids are not drawn each through its own view.
- **Tests.** `crates/grid-gpui/tests/accessibility.rs`: two grids side by side each open their own menu, and the first closes when the second takes focus and opens its menu; this already held, as each grid is drawn through its own view, and the test guards it.

## 2026-12-09: 1.0.0-rc.6

- The workspace is at version `1.0.0-rc.6`; `CHANGELOG.md` says what changed since 1.0.0-rc.5.

## 2026-12-09: the menu closes when the host moves focus

- **The component library** moves to ef4cf32, which lets code close a context menu and closes one when focus moves outside it and its trigger (G11).
- **The view** (`menu.rs`). The grid closes its cell and column menu whenever it takes focus back while the menu is open, as when the host focuses the grid in code (the grid is the menu's trigger, so the library leaves it open then); the keyboard is the grid's again.
- **Tests.** `crates/grid-gpui/tests/accessibility.rs`: the host-moves-focus test, ignored until now, passes; the other menu tests pass as before.

## 2026-12-09: accessibility types by the library's own names

- **The component library** moves to 762f29a, which names the accessibility node types under `isonomic_ui::a11y` (G10). The grid's accessibility code (`a11y.rs`, `element.rs`, `view.rs`) takes the node, rectangle, sort direction, role, subtree builder and synthetic node from there, by name, and no longer names the crate underneath.
- **Tests.** No behaviour changes; the accessibility tests pass as before.

## 2026-12-09: a pivot's row groups open and close in the grid

- **The view** (`grid-gpui`, `pivot_rows.rs`). `GridState::from_pivot` shows a pivot's row groups as a tree: `PivotTable::grouped()` adds a last column, `PIVOT_PARENT`, holding each row's parent (the row of the next field out above it), which the grid does not show and makes the tree by. A row group opens and closes as a tree row does (`toggle_group`, `set_row_open`, a press on its arrow, Alt+Right and Alt+Left), by row ID, so the selection stays on its rows. The arrow is drawn in the column of the row's own key, with no indent, since each field has its column; the last field's rows keep no room for one. Assistive technology hears whether a row group is open on the cell of its key.
- **Expansion by keys.** The grid starts with the groups the pivot's query closes (`query.expanded`, by path of keys) closed. `GridState::pivot_path(row)` gives a shown row's path of keys (none for the row of totals) and `GridState::pivot_expanded()` gives the grid's expansion by path of keys, to lay the pivot out again as it is shown.
- **Every row group laid out.** `PivotTable::new` lays out every row group, whatever the query's expansion, so each can be opened; when every group would pass `MAX_PIVOT_CELLS`, only those the expansion shows. `GridState::pivot_table_with` asks a paged source the same way (`every_row(query)`), and asks again with the query's expansion when the source refuses every group at that limit. A group whose rows were not given cannot be opened and counts as closed.
- **Tests.** `crates/grid-gpui/tests/pivot_rows.rs` (6): a row group closes and opens with its figures kept and the arrow in its key's column, the column of parents not shown, paths and the expansion by keys given back; a grid starts with the groups its query closes, opens one with Alt+Right, and laying the pivot out again with the grid's expansion shows the same rows; a press on the arrow closes a group, one past it does not, and assistive technology hears which groups are open; a paged source gives every row group, shown closed as asked; a group of the second of three fields has its arrow and open state in its own column, the column of parents is never offered nor restored by a saved view, and a grid shown flat gives no expansion; past the cell limit only the groups shown are laid out, and one not given has no arrow and counts as closed (`Only` the open groups).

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
