# Status

Newest first.

## 2026-12-09: row density

- **The view** (`anchor.rs`, `element.rs`, `paint.rs`, `checkbox.rs`). `GridState::set_density(Density, cx)` and `density()`: compact, normal (the default, as before) and comfortable rows, by the room above and below their text (0.125, 0.375 and 0.625 rem). A cell's text, a row not loaded's bar and a yes-or-no box sit in the middle of the row, whatever its height. Setting it keeps the first row shown first and emits `ColumnsChanged`. `GridViewState::density` keeps it (`grid_core::Density`, read capitalised or in lower case; one this version does not know reads as normal).
- **Tests.** `crates/grid-gpui/tests/density.rs` (3): the first row shown stays first when the density changes; rows shorter when compact and taller when comfortable, a box pressed in the middle of a compact row and low in a comfortable one; a saved view keeps the density and an empty one puts back normal.

## 2026-12-09: tree data over a paged source

- **The contract** (`grid-core`). `Capabilities::tree`; `Page::tree`, one `TreePlace { depth, children, open }` per row for a tree query, empty otherwise. Breaking: a `Page` written field by field names `tree` (a `Capabilities` one ends in `..Default::default()` or names it).
- **The source and window** (`grid-query`). `MemorySource::fetch` answers a tree query with the rows in tree order as its expansion shows them, windowed by range or key, each with its place, a group path refused. `PagedRows` takes a tree query from a source with the capability (refused without), and keeps each row's place (`PagedRow::tree`).
- **The view** (`tree_view.rs`). Over a paged source a tree draws as over a table: indent, arrows, a press on the arrow and Alt+Right / Alt+Left, by row ID; opening or closing a row fetches the rows again, as does an answered cell edit from here or elsewhere, since a changed parent moves rows. A depth past what is painted is drawn cut, not allocated. `GridState::tree_node` and the assistive state read the loaded rows' places.
- **Tests.** `crates/grid-query/tests/paged_tree.rs` (3): through the window in blocks, the tree the table gives, sorted, closed, filtered and with a row closed by its ID; refused without the capability, and a group path in a tree refused; a changed parent lays the tree out again. `crates/grid-gpui/tests/paged_tree.rs` (3): a paged tree drawn, closed by Alt+Left, opened by a press on the arrow and filtered as over a table; a source without the capability refuses it; a depth past what is painted is cut, not a panic.

## 2026-12-09: a saved view keeps the selection, the pinned rows and the scroll

- **The contract** (`grid-core`). `GridViewState` has `selection` (the ranges, each a `RangeRef` of two `CellRef` corners), `pinned_top` and `pinned_bottom`, and `scroll_anchor` (the first row and column of the part of the view that scrolls). `Skipped::Selection`: a range's corner or the anchor is not there. Views saved without them read as before (serde default). Breaking: a `GridViewState` written field by field names them or ends in `..Default::default()`.
- **The view** (`view_state.rs`, `anchor.rs`). `view_state()` saves the ranges by row and column IDs (a range with a corner on a group row is not saved), the row pins and the anchor each frame notes. `set_view_state` finds each range by its corners after the query is restored (the active cell alone when none is found), pins rows as far as there are rows, and scrolls the anchor's row and column to the start of the scrolling part in the next frame; a view with no anchor leaves the scroll where it is; a view saved before the next frame keeps the anchor asked for; an active cell that is gone goes to the end of the last range. Over a paged source, ranges and the anchor are found among the rows loaded when the view is restored, and pinned rows clipped to the rows known then. On a grid on a pivot the ranges and the anchor are not saved, since a pivot laid out again gives its rows other IDs (its active row is kept by keys).
- **Tests.** `crates/grid-gpui/tests/view_keeps.rs` (3): two ranges, a row pinned at each end and the scroll come back after a sort, unpinning and scrolling away, and saving again gives the same; a range whose row is gone and an anchor that is gone are said, the active cell alone is selected, and more pinned rows than there are pin as far as they go; a view saved at once after a restore keeps the scroll asked for, and a lost active cell goes to the last range's end. `crates/grid-core/tests/view_state.rs`: the new fields read back.

## 2026-12-09: 1.0.0-rc.8

- The workspace is at version `1.0.0-rc.8`; `CHANGELOG.md` says what changed since 1.0.0-rc.7.

## 2026-12-09: a mark on a filtered column's title

- **The view** (`state.rs`, `a11y.rs`). A column the view's filter tests, from its menu or the filter builder, shows a dot after its title (and after its sort arrow): "Amount ↑ •". `GridState::is_filtered(column)` says so, and assistive technology hears "Filtered" as the title's description (`AccessibleNode::filtered`). The dot is text in the title, so it follows the header's font and tokens (chosen over an icon, which the drawn header has no place for yet).
- **Tests.** `crates/grid-gpui/tests/filter_mark.rs`: a column filter and a builder filter mark the columns they test, with the sort arrow before the mark; assistive technology hears which titles are filtered; clearing them takes the marks away.

## 2026-12-09: trees, header groups and pivots in the integration guide

- **Docs.** `docs/integration-pivot.md` is new: rows as a tree, groups of columns in the header, and a pivot in a grid (laying it out over a table or a paged source, row groups, order, drill-through, keys of a row, saving and restoring it by `pivot_query()` and `view_state()`, and what a paged source that pivots answers). `INTEGRATION.md` links it, and its "Not in v1" no longer lists group paths, aggregates and paging by key for a paged source or grouped headers, which are built.

## 2026-12-09: a pivot's active cell kept by its group's keys

- **The contract** (`grid-core`). `GridViewState::active_pivot_row: Option<PivotRowRef>` (`PivotRowRef::Group(keys)` or `PivotRowRef::Totals`): on a grid on a pivot, the active cell's row by what it is. A view saved without it reads as before (serde default). Breaking: a `GridViewState` written field by field names it or ends in `..Default::default()`.
- **The view** (`view_state.rs`, `pivot_rows.rs`). `view_state()` on a grid on a pivot saves the active row by its keys; `set_view_state` finds it by them over the pivot laid out again, whatever the rows' IDs are, `active` still naming the column. A group that is gone, or hidden under a closed one, is said (`Skipped::Active`) and the first cell is active; elsewhere the active cell is found by row ID as before.
- **Tests.** `crates/grid-gpui/tests/pivot_saved.rs`: the active cell stays on its group over the pivot laid out again over data whose rows have other IDs; the row of totals is found as such; a group gone is said. `crates/grid-core/tests/view_state.rs`: the saved row by keys reads back.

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

Earlier entries: [`status-2026-12-09-6.md`](status-2026-12-09-6.md), [`status-2026-12-09-5.md`](status-2026-12-09-5.md), [`status-2026-12-09-4.md`](status-2026-12-09-4.md), [`status-2026-12-09-3.md`](status-2026-12-09-3.md), [`status-2026-12-09-2.md`](status-2026-12-09-2.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08-4.md`](status-2026-12-08-4.md), [`status-2026-12-08-3.md`](status-2026-12-08-3.md), [`status-2026-12-08-2.md`](status-2026-12-08-2.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-06.md`](status-2026-12-06.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-25.md`](status-2026-11-25.md).
