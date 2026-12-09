# Changelog

## Unreleased

### Added

- A pivot's rows ordered by a figure in a grid: a press on a figure's title orders the row groups under each parent, the row of totals staying last (`PIVOT_TOTALS`, a second hidden column from `PivotTable::grouped`); `GridState::pivot_order()`.
- A pivot's saved view restores over the pivot laid out again: on a grid on a pivot, `view_state()` saves open groups by keys and `set_view_state` reads them so, with columns, widths and the order by a figure; `GridState::pivot_query()` gives the query to lay the pivot out again with.
- Drill-through from a pivot's figure in a grid: Enter, F2 or a double click emits `GridEvent::DrillThrough` with a `DrillThrough` (the row group's keys, the `PivotColumn`, and the flat query whose rows make the figure); `GridState::drill_through(row, column)`.

### Changed

- A saved view of a grid on a pivot holds its open groups by keys; one saved before, holding them by row ID, restores with its groups open.
- `GridEvent` is `PartialEq` but no longer `Eq`.

## 1.0.0-rc.6, 9 December 2026

The sixth release candidate for 1.0.0. It brings a pivot's outer keys in a header of several levels and its row groups opening and closing in the grid, and the component library at ef4cf32, whose accessibility types the grid now takes by the library's own names and whose context menu code can close. Pin it by commit or tag.

### Added

- Levels of column groups above the titles: `GridState::set_column_groups` with `ColumnGroup` (a title over columns by ID), one row of the header per level, a span per stretch of neighbouring columns; `column_groups` and `GridView::drawn_column_groups`. A pivot's outer keys shown that way: `PivotTable::grouped` and `GridState::from_pivot`.
- A pivot's row groups open and close in the grid: `GridState::from_pivot` shows them as a tree under the row of the next field out, by a column of parents `PivotTable::grouped` adds (`PIVOT_PARENT`, never shown), opened and closed as a tree's rows are (`toggle_group`, `set_row_open`, a press on the arrow, Alt+Right and Alt+Left), with the arrow in the column of the row's own key and the open state told to assistive technology there. The grid starts with the groups the pivot's query closes closed; `GridState::pivot_path(row)` and `GridState::pivot_expanded()` give a row's keys and the grid's expansion by keys, to lay the pivot out again as shown. `PivotTable::query` and `PivotTable::path`.

### Changed

- `PivotTable::new` lays out every row group, whatever the query's expansion, so each can be opened in a grid (only those the expansion shows when every group would pass `MAX_PIVOT_CELLS`); `GridState::pivot_table_with` asks a paged source the same way, with `grid_gpui::every_row(query)`, and asks again with the query's expansion when the source refuses every group at that limit. `PivotTable::table` therefore holds the rows under closed groups too.
- `PivotTable::grouped` gives a last column, `PIVOT_PARENT`, holding each row's parent.
- The component library is at ef4cf32. Accessibility code takes its types from `isonomic_ui::a11y`, by name. Its repository has a new address, which `crates/ui/Cargo.toml` names: a host that also depends on the library pins it by that address, or it gets a second copy whose types do not match the grid's.
- `PivotTable::from_result` refuses a source's pivot whose header has more levels than the pivot has fields across the top.

### Fixed

- The cell and column menu closes when the host moves focus to the grid in code, through the component library's `ContextMenuHandle::close`; before, it stayed drawn without the keyboard.

## 1.0.0-rc.5, 9 December 2026

The fifth release candidate for 1.0.0. It brings tree data, the pivot (headless, shown in a grid as a read-only table, and asked of a paged source), the component library at b63c64c with rows that hold their cells for assistive technology and its menu opened from the keyboard, and the keyboard menu closing when focus moves. Pin it by commit or tag.

### Added

- A pivot over a paged source: `Capabilities::pivot`, `SourceRequest::Pivot`, `SourceReply::Pivot`, `DataSource::pivot` (answered by `MemorySource`), `PagedRows::ask_pivot` with `Answer::Pivot`, and `GridState::pivot_table_with`, which lays a pivot out over a table at once or over a paged source when it answers. `PivotResult`, `PivotRow` and `HeaderSpan` live in `grid_core` (still named by `grid_query`), with `PivotResult::new`.
- Assistive technology is given a row per row in view holding its cells, the titles first, and the active cell as the grid's active descendant, through the component library's synthetic node trees. Shift+F10 and the Menu key open the same menu as a secondary click, through its context menu handle. The component library is at b63c64c.
- Tree data: `ViewQuery::tree` (`TreeSpec { parent }`) shows the rows under the rows a column of references names, siblings in the query's sort, a kept row bringing its ancestors; loops and missing parents end at a root. `ViewResult::tree` and `grid_query::TreeNode` say which rows have rows under them and whether they are open (by `[Value::Ref(id)]` in the expansion). In the view, `GridState::set_tree`, `tree_node` and `set_row_open`: the first cell is indented with an arrow that a press, or Alt+Right and Alt+Left, opens and closes (`ExpandRow`, `CollapseRow`). Rows are not moved in a tree view, as in a sorted or grouped one.
- Pivot, headless: `ViewQuery::pivot` (`PivotSpec`, `PivotField`, `PivotTotals`), `grid_query::pivot` giving a `PivotResult` (`PivotColumn` with a stable `id`, `PivotRow`, totals, header spans), `ViewQuery::drill_through` for the flat query behind a cell, and the limits `MAX_PIVOT_FIELDS`, `MAX_PIVOT_COLUMNS` and `MAX_PIVOT_CELLS`.
- `grid_gpui::PivotTable`: a pivot laid out as a read-only table to show in a grid, with its columns titled by their keys and figures, figures in the format and choices of the column they read, a row of totals, and `drill_through(row, column)`.

### Changed

- `Capabilities` has a new field, `pivot`: a `Capabilities` written field by field names it or ends in `..Default::default()`.
- `ViewQuery` has a new field, `pivot`; `execute` refuses a query with one.
- `ViewQuery` and `ViewResult` have a new field, `tree`; a literal of either names it or, for `ViewQuery`, ends in `..Default::default()`. A paged source is not asked for a tree: it is refused with "the source does not support tree data".

### Fixed

- The menu opened from the keyboard closes when focus moves elsewhere, as by the host's own code; before, only a click outside closed it, and focus moved in code left it open and drawn without the keyboard. A window going to the back leaves it open. `GridView::is_key_menu_open`.

## 1.0.0-rc.4, 9 December 2026

A fix to 1.0.0-rc.3 for read-only tables.

### Fixed

- A read-only table (every column read-only, or a source that takes no edits) refuses a paste with `GridEvent::Refused("the table is read-only")`, as it refuses adding, deleting and filling rows; before, a paste past the last row added its extra lines as new, empty rows, which `take_changes` handed on. Every edit a user makes that adds, deletes or moves rows is checked the same way, whatever action makes it, and the menu's Paste entry is disabled on such a table. A cut there still copies and changes nothing.

## 1.0.0-rc.3, 9 December 2026

The third release candidate for 1.0.0, for apps to integrate against. It brings paging by key, grouping over a paged source made whole (budget, edits, figures), and accessibility, and it opens the enums a host matches on to new variants (`#[non_exhaustive]`), so later candidates can add reasons, changes, requests and events without breaking a host. Pin it by commit or tag.

### Added

- The grid is a node of the accessibility tree, a grid with its row and column counts, and gives the column titles (with their sort) and the cells in view (row and column index, title as name, shown text as value, selected, read-only) as nodes under it, and group rows as row headers that say whether they are open, while assistive technology is connected. The active cell is the grid's active descendant and the focused frame's value. `GridView::set_accessible_name`, `describe_for_assistive_technology`, `accessible_nodes` and `focus_outline`; `AccessibleNode` and `AccessibleRole`.
- Shift+F10 and the Menu key open the cell and column menu under the active cell (`OpenMenu`).
- The find and search fields, the filter menu's value field and the builder's value fields have accessible names.
- `PagedRows::know_rows`: the rows run at least this far, as a find's match past those known says.
- A group row shows the query's aggregates in the cells of the columns they read, named and in the column's format ("Sum 1,250 · Max 90"), over a table or a paged source; its first cell runs up to the first of them.
- Cell edits in a grouped view over a paged source: shown at once, sent, kept over the blocks that arrive while they wait, held when refused, and followed by a fetch of every level once taken, as a cell can move its row to another group. A copy of loaded rows in a grouped paged view, group rows included, is made at once without a fetch.
- `SourceError::Refused`: refused by the grid in this view, whatever the source can do, with the reason as its text.
- `grid_core::path_hash`: a hash of a group path that agrees with `Value::same_path`.
- Paging by key over a paged source. A source whose new `Capabilities::seek` is on is asked for the block next to loaded rows `After` the last of them or `Before` the first after it, including an open group's data rows; jumps, and blocks with no loaded neighbour, still ask by position, and a block of the margin waits for a neighbour being fetched so it can be asked by key. While an edit that may move rows waits, blocks are asked by position. A row asked next to that the source no longer knows (`UnknownRow`), or rows before one that fall short of the block, are asked again by position, unreported. `DelayedSource::prefer_seek`.
- Grouping and aggregates over a paged source. With `group_by`, the top level is fetched as group rows (key, count, aggregates) and each open group's rows by its path of keys, windowed like flat rows; the groups open are the query's expansion, held by keys. `PagedRows::group` (and `PagedGroup`), `is_grouped` and `totals`.
- `ViewQuery::same_as`: whether two queries ask the same, with a not-a-number equal to itself. A paged window and its find answers use it, so a query with a not-a-number group open is not taken for a new one.
- `Page::totals`: the query's aggregates over the level's data rows, the view's totals at the top level. `MemorySource` fills it.
- `GridState::aggregate_text` and `total_text`: a group row's aggregates and the view's totals in the format of the column each reads, durations as durations and counts plainly, over a table or a paged source.
- `PagedRows::is_fresh`: whether a loaded row is current, not waiting to be fetched again after a reload.
- `Editing::is_shown`: whether the edited row is loaded, so the editor is drawn in its cell.
- Undo and redo of row inserts, deletes and moves over a paged source. The step is what the source answered; undo sends the inverse through the same source, so a deleted row comes back under its ID where it was. While the source has not answered a row change, undoing it is refused with the reason, and undo and redo go one at a time; a refused undo keeps its step, and so does a refused redo unless a new edit came after it.
- `PagedRows::hold_refused`, `is_held` and `release`: refused cells that keep the values refused until put back, typed again or given a value by the source.
- Facets and find over rows not loaded: `SourceRequest::Facet` and `Find`, `SourceReply::Facet` and `Found`, `FacetRequest`, `FindRequest`, `FindStep`, `FindReply`, and `Capabilities::facet` and `find` (off by default). `DataSource::facet` and `find` default to `Unsupported`; `Immediate`, `DelayedSource` and `MemorySource` answer them.
- `grid_query::facet_for`, `find_step` and `value_holds`; `semantics::lookup_cases` and `check_lookups`, the shared cases for both.
- `PagedRows::ask_facet`, `ask_find`, `gather`, `forget`, `is_asking`, `loaded_positions` and `max_gather_rows`; `Polled::answers` and `Answer`; `PagedConfig::max_gather_rows`.
- `GridState::facet_lookup` (and `Lookup`), `copy_cells_with` and `export_text_with`; `GridView::filter_menu_waiting` and `filter_menu_unlisted`.

### Changed

- The enums a host matches on and that may grow are `#[non_exhaustive]`: `SourceError`, `Change`, `Edit`, `SourceRequest`, `SourceReply` (`grid_core`), `ImportError` and `BadField` (`grid_formats`), `Skipped` (`grid_core`), `Answer` (`grid_query`), and `GridEvent` and `Lookup` (`grid_gpui`). A match on one of them outside its crate ends with a wildcard arm (`_ =>`). A `PagedSource` answers a request of a kind it does not know with any reply holding an error, such as `SourceReply::Page(Err(SourceError::Unsupported("this request")))`: the grid takes a reply of another kind than the request waits for as that request failing, with the reply's error (or `Unsupported` when it holds none), so nothing waits for good. New variants can then come in a minor version.
- In a grouped paged view, rows added, deleted or moved and gathers of rows not loaded are refused with `SourceError::Refused` ("rows cannot be added, deleted or moved while a paged view is grouped", "rows not loaded cannot be copied or exported while a paged view is grouped") instead of `Unsupported`, which read as if the source could not. `SourceError` has the new variant.
- `Capabilities` has a new field, `seek` (off by default; `MemorySource` leaves it off): a `Capabilities` written field by field names it or ends in `..Default::default()`.
- `Page` has a new field, `totals`; a source that builds pages field by field sets it (empty when the query asks for no aggregates).
- A paged source whose capabilities say `group` and `aggregate` is asked for grouped queries and aggregates instead of having them refused; one that does not is refused with "the source does not support grouping" or "aggregates". In a grouped paged view, edits and copies that fetch rows are refused with the reason.
- Over a paged source, a refused batch of cell edits leaves its cells on the values refused, marked failed with the source's reason, until dismissed (`dismiss_failure`, `dismiss_failures`, or the menu's "Put back the saved value"), typed again or given a value by the source, as over a table saved with `send_changes`. Before, the old values came back at once. A host that wants that calls `dismiss_failures` on the `GridEvent::Refused`. `PagedRows` on its own still puts them back at once unless `hold_refused` is on.
- Over a paged source, a refused edit and a row change no longer clear undo: the refused batch is not a step, and the steps after it that set the same cell go back to what the source holds.
- Over a paged source, an open editor whose row is not loaded after a new query or after scrolling keeps its text and comes back on its row when it is loaded again, instead of closing. It closes, writing nothing, when the source deletes the row, or when every row of the query is loaded without it. A commit while the row is not loaded is refused with `GridEvent::Refused` ("the row being edited is not loaded").
- The sum and average of a duration column are durations, shown in the column's own form, instead of floats of microseconds; the average is rounded to the microsecond. The selection summary totals durations the same way.
- A selection that mixes durations with other numbers shows its count only in the status bar: a length of time and a plain number are neither added nor compared.
- `SourceRequest`, `SourceReply` and `Capabilities` have new variants and fields: a `PagedSource` that matches requests exhaustively answers `Facet` and `Find` (with `Unsupported` when its capabilities leave them out), and a `Capabilities` written field by field names `facet` and `find` or ends in `..Default::default()`. `Facet` and `FindMatch` live in `grid_core`; `grid_query` still names them.
- Over a paged source, copy (and the Copy key) fetches the rows of the range not loaded and writes the clipboard when all are in; clear, cut, fill, paste and deleting rows over rows not loaded are refused instead of touching only the loaded ones.

### Fixed

- An active group row is drawn with the focus outline across its first cell; before, the keyboard's place did not show on a group row.
- In a grouped paged view, the rows of a group gone from its level are let go at once, whatever the level's size, instead of staying held until the group is closed.
- Over a paged source, rows a find's match said are there stay laid out when a page asked before the match arrives with a lower count or comes back short.
- Over a paged source, a copy or export that fetches rows copies the columns shown when it was asked, and a find's match lands on its own column, when columns are moved or hidden before the source answers. A match past the rows known under a count not known is gone to and loaded instead of refused. A find the source cannot answer says why in the find bar. An edit refused while its undo waits leaves no step of undo or redo that changes nothing.
- In a grouped paged view, a block that came back with fewer rows than its level's count says it holds is asked again for the rest; before, a row past the count first given never loaded.
- In a grouped paged view, data rows not wanted are let go past the byte budget as well as the row budget; the levels of a group that vanished from the source go with it; a group of groups opens in one step instead of shifting its rows as each level under it arrives; and laying out many open groups no longer takes time in the square of their number.
- On a paged grid, find found nothing and the filter menu's checklist was empty; both now work over every row of the query, loaded or not. A paste over placeholder rows no longer lands its lines on the loaded rows after them.
- A row whose only field is empty is written as `""`, so a one-column copy, export or paste with an empty cell keeps every row in its place (#37). `read_delimited` reads a blank line in one-column text as an empty field, as import does, and a paste keeps a last row that is empty; a blank last line is still dropped. Other programs receive a copied empty cell as `""`.
- A decimal with more than 28 places reads back from its plain text, so it survives copy, paste, the typed clipboard payload and import; any scale up to 255 whose digits fit the 128-bit mantissa is read (#59).

## Earlier releases

1.0.0-rc.2 and before: [`docs/changelog-1.0.0-rc.2.md`](docs/changelog-1.0.0-rc.2.md).
