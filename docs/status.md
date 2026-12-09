# Status

Newest first.

## 2026-12-09: edits over rows not loaded

- **The view** (`paged_held.rs`). Over a paged source, clear, cut, paste, fill and delete over a range that holds rows not loaded no longer refuse: the rows of the range are fetched first, in pages, as a copy fetches them; then the edit runs over the selection it was asked for, the fetched rows held apart from the cache while it runs, and goes to the source as one `Apply`, all or nothing, with pending and failed cells as any edit. The selection goes back to the one asked for. A range of more rows than `PagedConfig::max_gather_rows` is refused ("cannot clear more than … rows at once while some are not loaded"); a new query, reload or newer copy before the rows are in drops the edit with `Refused("could not clear: …")`; nothing is sent before every row is in.
- **Undo.** A step's cells of rows not loaded are sent back with what the step set them to as their current value, so undo and redo of such a batch go through the source too.
- **Headless.** `PagedRows::send_known(edits, known)` takes a cell of a row not in the cache when `known` gives its value; `send` is `send_known` with nothing known. A gather refused in a grouped view says "rows not loaded cannot be fetched while a paged view is grouped".
- **Product choice.** The specification asked for one predicate-based edit sent to a source that declares it; no source does, and a bounded range is fetched and edited by row ID instead, the conventional way. Predicate-based edits for ranges past one fetch stay open.
- **Tests.** `crates/grid-gpui/tests/paged_unloaded_edits.rs` (5): clearing every row fetches them, sends one batch of every cell, and undo puts every value back through the source; paste, fill and cut of whole columns, the clipboard holding every row; deleting every row; the edit runs over the selection asked for after the user moved; the gather limit and a sort meanwhile. `grid-query/tests/paged_edits.rs`: a cell of a row not loaded is refused unless known. The refusal test in `paged_gather.rs` now checks that edits over loaded rows go at once.
- **Code and specification.** `docs/spec/interaction.md` (bulk actions) and `docs/spec/paged.md` say what is built; `docs/integration-paged.md` too.

## 2026-12-09: 1.0.0-rc.12

- The workspace is at version `1.0.0-rc.12`; `CHANGELOG.md` says what changed since 1.0.0-rc.11.

## 2026-12-09: master and detail, finished

- **The arrow** (`detail_arrow.rs`). A row that can show a detail band (rows have bands, it is a loaded data row, it is not pinned) shows ▸ or ▾ at the start of its first cell; in a tree or pivot the arrow is hollow (▹ ▿) and comes before the tree's own, whose press area moves right by it. A press on it opens and closes the band; one on the text selects as before. A yes-or-no first column keeps its box there and draws no arrow; its rows' bands open by key. A pinned row shows no band, and `toggle_detail`, Alt+Enter and Alt+Right open none on it.
- **Keys.** Alt+Enter (`grid::ToggleDetail`) opens and closes the active row's band, in a tree too, and does nothing while a cell is being edited; Alt+Right and Alt+Left keep opening and closing groups and tree rows first, and the band on other rows. Alt+Enter is the conventional key for opening a row's details; `docs/keys.md` lists it.
- **Assistive technology.** Each band's element sits in a region named "Details of" its row's first cell. `AccessibleNode::details` is the first cell's open state, told as its description ("Details open" or "Details closed") and as the row's expanded state where the row has no tree of its own. The framework has no relation from a row node to another element yet, so the row does not point at its region.
- **The frame after an insert or delete.** Bands were placed from the last frame's rows with this frame's IDs, so for one frame after a row was added or deleted above an open band, the band showed under the wrong row (with that row's element). They are placed now from the rows as laid out at render, at the scroll as it is.
- **Drawn text.** Lines kept by cell were dropped only when the data changed, so a band opened or rows pinned could leave a cell drawn with the text it had before; they are dropped now when the result (held, and counted, so a new one is never taken for it), the bands, the band height or the row pins change too.
- **Tests.** `crates/grid-gpui/tests/detail_arrow.rs` (9): the arrow and its turn in the drawn text, none without bands or on a pinned row; a press on the arrow and one on the text; Alt+Enter, and not while editing; a tree with Alt+Right/Left on the tree, Alt+Enter on the band, and both arrows pressed; the nodes for assistive technology; every band the host is asked for, in every frame after a delete and an insert above it, is the open row's, where it belongs (this one fails without the fix); a yes-or-no first column; a pinned row; a tree row's expanded state from its tree first, else its band.
- **Code and specification.** `docs/spec/view.md` B10 (Master / detail) says what is built; `docs/keys.md` and `INTEGRATION.md` (Master and detail) have the keys and the host's steps. Not yet: a relation from the row to its region; over a paged source a band shows once its row is loaded, as before.

## 2026-12-09: smaller files

- `element.rs` paints through `element_paint.rs`, so the grid element has room to grow under the size limit. Nothing it draws changed.
- `docs/spec/view.md` is split by topic: B9 (interaction) and B11 (view state) are in `docs/spec/interaction.md`; the text is unchanged. The paged part of `INTEGRATION.md` is in `docs/integration-paged.md`, with a pointer where it was.
- **Code and specification.** No behavior changed; `docs/spec.md` lists the new part.

## 2026-12-09: 1.0.0-rc.11

- The workspace is at version `1.0.0-rc.11`; `CHANGELOG.md` says what changed since 1.0.0-rc.10.

## 2026-12-09: master and detail

- **The view** (`detail.rs`). `GridState::set_detail_rems(Some(rems), cx)` gives rows a detail band of that height (at most 100 rem; not a finite height above zero is none), and `set_detail_open(id, open, cx)`, `is_detail_open(id)` and `toggle_detail(row, cx)` open and close a row's band by its ID, so it stays with the row through sorting and filtering; Alt+Right and Alt+Left do so on a data row when rows have bands. `GridView::set_detail(|id, window, cx| element)` gives the host's element for a row's band, drawn under the row across the grid, between the header and pinned rows, taking presses over it and passing the wheel on to the grid. A row with its band open is taller by the band (an exception on the axis); its cells keep their height above it (`cell_bounds`, the accessible cells, the drag's scroll step), and moving onto it shows its cells, not the band. A band moves with its row in the frame that scrolls; after other changes it follows in the next frame. The open rows' places are found once per result and change, and a deleted row's band goes with it. Bands are drawn for scrolling rows; a pinned row shows none and is not made taller. `GridLayout::reveal_cell` reveals a cell no taller than a height.
- **Not yet.** A band's element is the host's own and is not given to assistive technology by the grid; there is no arrow to press for it; in a tree view Alt+Right and Alt+Left open and close the tree's rows, not bands; over a paged source a band shows once its row is loaded.
- **Tests.** `crates/grid-gpui/tests/detail.rs` (7): a band sits under its row, the rows after it move down by its height and the row keeps its own, and it follows its row through a sort and goes with the bands; Alt+Right and Alt+Left open and close it; a height that is no height is none and a huge one is cut; a small table with two bands keeps its cells' height and a deleted row's band goes; a pinned row's band is not drawn over the pins and the row is not made taller; a band moves with its row in the frame that scrolls; a row with a band taller than the view is revealed by its cells.

## 2026-12-09: 1.0.0-rc.10

- The workspace is at version `1.0.0-rc.10`; `CHANGELOG.md` says what changed since 1.0.0-rc.9.

## 2026-12-09: types that may grow no longer break hosts

- **The API** (all crates). Structs a host builds that may gain fields are `#[non_exhaustive]` with constructors (`Page::new` with `with_totals` and `with_tree`, `TreePlace::new`, `FetchRequest::new`, `FacetRequest::new`, `FindRequest::new`, `FindMatch::new`, `PivotColumn::new`, `PivotOrder::new`, `PivotRow::new`, `ViewResult::new`, `ColumnGroup::new`; `PivotSpec::new` with `with_totals` and `with_row_order`); structs a host only reads are `#[non_exhaustive]` (`HeaderSpan`, `PagedRow`, `PagedGroup`, `Polled`, `Settled`, `RowStatus`, `Summary`, `StatusLine`, `StatusText`, `Copied`, `Outgoing`, `DrillThrough`, and `Export` and `TreeNode` with `new`); `ImportColumn` is built with `named`, `at` and `inferred`; `PageRow`, `PageRequest`, `Density`, `PivotRowRef` and `EditorKind` may gain variants. `SortKey::new` and `Aggregate::new` are new for the small types that stay plain. Structs with a `Default` stay open to literals ending in `..Default::default()` (`Facet` gains one). `CHANGELOG.md` shows how hosts write each now.
- **Tests.** Every test and example builds these the way a host now does; `Page::new`'s documentation example runs.

## 2026-12-09: 1.0.0-rc.9

- The workspace is at version `1.0.0-rc.9`; `CHANGELOG.md` says what changed since 1.0.0-rc.8.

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

Earlier entries: [`status-2026-12-09-7.md`](status-2026-12-09-7.md), [`status-2026-12-09-6.md`](status-2026-12-09-6.md), [`status-2026-12-09-5.md`](status-2026-12-09-5.md), [`status-2026-12-09-4.md`](status-2026-12-09-4.md), [`status-2026-12-09-3.md`](status-2026-12-09-3.md), [`status-2026-12-09-2.md`](status-2026-12-09-2.md), [`status-2026-12-09.md`](status-2026-12-09.md), [`status-2026-12-08-4.md`](status-2026-12-08-4.md), [`status-2026-12-08-3.md`](status-2026-12-08-3.md), [`status-2026-12-08-2.md`](status-2026-12-08-2.md), [`status-2026-12-08.md`](status-2026-12-08.md), [`status-2026-12-07.md`](status-2026-12-07.md), [`status-2026-12-06.md`](status-2026-12-06.md), [`status-2026-11-29.md`](status-2026-11-29.md), [`status-2026-11-25.md`](status-2026-11-25.md).
