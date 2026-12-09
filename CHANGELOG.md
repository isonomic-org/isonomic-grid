# Changelog

## Unreleased

### Added

- A performance baseline for 1.0 (`docs/perf-baseline.md`): `cargo xtask perf` times a frame's reading of the visible cells, sorts by an integer and a text column, a cell edit and a 1,000-cell paste and fill with their undo, each followed by the view worked out again, at 100,000 and 1,000,000 rows, and gives each median as a ratio to a reference pass measured in the same run. The `frames` example gives its means as ratios to the same reference. The example's tests check its counters, not times.

### Changed

- The component library is at 94ece24, past the removal of its former component names (none of which the grid used). Hosts move both revisions in their stanzas, as `INTEGRATION.md` says.

## 1.0.0-rc.13, 9 December 2026

The thirteenth release candidate for 1.0.0. It works out a big table's queries in the background, edits rows of a paged source that are not loaded, and gives a grid colors of its own over the component library's theme. Pin it by commit or tag.

### Added

- `GridTheme` and `GridView::set_theme`, `theme`: a grid's own colors over the component library's theme (background, text, titles' text and background, lines, selection, active cell, refused-edit rule, hover, press, changed and pending cells, group rows) and striped rows; each color left out is the library's. `GridView::drawn_wash(row, column)` gives the row color the last frame drew behind a cell, and `drawn_theme(cx)` the colors the grid draws with now.
- Over a paged source, clear, cut, paste, fill and delete over a range that holds rows not loaded fetch those rows first, in pages, then run over the selection they were asked for and go to the source as one batch; undo and redo send the inverse batch whether or not the rows are loaded. More rows than `PagedConfig::max_gather_rows` are refused with the reason. `grid_query::PagedRows::send_known` sends cells of rows not loaded when what they hold is known. A gather that finds the end under a count not known sets the view's end, as a fetch does.
- Queries of big tables in the background: over a table of at least `grid_gpui::BACKGROUND_ROWS` (100,000) rows, each query and each pivot asked with `pivot_table_with` is worked out off the window's thread, the old rows shown until the new ones are in; newer queries and edits cancel the work under way. `GridState::set_background_rows(Option<usize>, cx)`, `background_rows()`, `is_computing()`; `GridEvent::Computing(Computing)` with `Computing::Started`, `Finished` and `Cancelled`; `StatusText::computing` ("Updating rows…").
- `grid_query::Cancel`, `execute_until(table, query, &cancel)` (a run that stops between stages once the flag is set) and `check(table, query)` (refuses what `execute` would, without running it). `MemorySource::snapshot()`, `cached(query)` and `keep(version, query, result)`.

### Fixed

- A change from elsewhere that moves rows and sets the cell being edited says that a newer value arrived; it compared the cell of the row then at the editor's place.

### Changed

- A gather refused in a grouped paged view says "rows not loaded cannot be fetched while a paged view is grouped".
- Over a table of 100,000 rows or more, `pivot_table_with` calls `done` once the pivot is laid out in the background, not at once, and the rows a query change shows come in later; set `set_background_rows(None, cx)` for the earlier behavior. Each edit made while a query or a pivot runs in the background copies the table once, on the window's thread.

## 1.0.0-rc.12, 9 December 2026

The twelfth release candidate for 1.0.0. It finishes master and detail: an arrow to press on a row that can show a band, Alt+Enter, a region named for its row for assistive technology, and no band under the wrong row after an insert or delete. Pin it by commit or tag.

### Added

- A row that can show a detail band has an arrow at the start of its first cell (▸ ▾, hollow ▹ ▿ in a tree or pivot; none where that cell is a yes-or-no box); a press on it opens and closes the band. Pinned rows show no band, and `toggle_detail` opens none on them. Alt+Enter (`grid::ToggleDetail`) does so from the keyboard, in a tree view too, where Alt+Right and Alt+Left keep opening and closing tree rows.
- The band's element sits in a region named for its row for assistive technology; `AccessibleNode::details` says whether a row's details are open, told as the first cell's description and, on a row with no tree of its own, as its expanded state.

### Changed

- The paged part of `INTEGRATION.md` is in `docs/integration-paged.md`, and B9 and B11 of the specification are in `docs/spec/interaction.md`; the text is the same.

### Fixed

- A detail band no longer shows under the wrong row in the frame a row is added or deleted above it.
- A cell's drawn text follows a band opened or rows pinned at once, though the row's data did not change.
- The focused grid's text for assistive technology gives the active cell's text without a tree's arrows.

## 1.0.0-rc.11, 9 December 2026

The eleventh release candidate for 1.0.0. It brings master and detail: a band under a row that the host fills with its own element, opened and closed by the row's ID. Pin it by commit or tag.

### Added

- Master and detail: `GridState::set_detail_rems`, `detail_rems`, `set_detail_open`, `is_detail_open`, `toggle_detail`, and `GridView::set_detail(|id, window, cx| element)` for the host's element under an open row, held by row ID; Alt+Right and Alt+Left open and close it. `GridLayout::reveal_cell(view, (row, column), height)` reveals a cell no taller than a height.

### Changed

- A row with its detail band open is taller by the band; `GridView::cell_bounds` gives its cells' own height, and moving onto it shows its cells.
- `GridState::set_row_open(row, open, cx)` on a data row opens or closes its detail band when rows have bands (it did nothing there before). Pinned rows show no band and are not made taller.

## 1.0.0-rc.10, 9 December 2026

The tenth release candidate for 1.0.0, an API pass before 1.0: the structs a host builds that may gain fields are built with constructors (or literals ending in `..Default::default()`), and the types a host reads and the enums that may grow are non-exhaustive, so later additions do not break hosts. Pin it by commit or tag.

### Breaking

Structs a host builds or reads that may gain fields no longer break hosts when they do:

- Built with a constructor, marked `#[non_exhaustive]`: `Page::new(rows, count)` with `.with_totals(..)` and `.with_tree(..)`; `TreePlace::new(depth, children, open)`; `FetchRequest::new(query, group_path, page)`; `FacetRequest::new(query, column, needle, limit)`; `FindRequest::new(query, columns, needle, from, step)`; `FindMatch::new(id, column, row, column_at)`; `PivotColumn::new(path, value)`; `PivotOrder::new(column, direction)`; `PivotRow::new(depth, path, count, open, cells)`; `ViewResult::new(rows, matched, totals)` (and `Default`); `ColumnGroup::new(title, columns)`; `ImportColumn` (built with its `named`, `at` and `inferred` as before). `PivotSpec::new(rows, columns, values)` with `.with_totals(..)` and `.with_row_order(..)` is new too.
- Read only, marked `#[non_exhaustive]` (a pattern on them ends in `..`, as one on a received `FetchRequest`, `FacetRequest` or `FindRequest` does): `HeaderSpan`, `PagedRow`, `PagedGroup`, `Polled`, `Settled`, `RowStatus`, `Summary`, `StatusLine`, `StatusText`, `Copied`, `Outgoing`, `DrillThrough`; `Export` (built with `Export::new`) and `TreeNode` (`TreeNode::new`) too.
- Enums that may gain variants, marked `#[non_exhaustive]` (a match ends in `_ =>`): `PageRow`, `PageRequest`, `Density`, `PivotRowRef`, `EditorKind`.
- Structs with a `Default` stay open to struct literals that end in `..Default::default()`: `ViewQuery`, `Capabilities`, `GridViewState`, `PivotSpec`, `PivotTotals`, `PagedConfig`, `FindReply`, and now `Facet` (`ViewResult` and `TreePlace` have a `Default` but are built with `new`). Small complete types stay plain, with new constructors: `SortKey::new(column, direction)`, `Aggregate::new(column, function)`; so do the core data types matched everywhere (`Value`, `ColumnType`, `ViewRow`, `Filter`, `Condition`, `AggregateFn`, `Compare`, `Count`).

```rust
// Before                                              // Now
Page { rows, count: Count::Exact(n), totals, tree }    Page::new(rows, Count::Exact(n)).with_totals(totals).with_tree(tree)
FetchRequest { query, group_path, page }               FetchRequest::new(query, group_path, page)
PivotColumn { path: vec![], value: 0 }                 PivotColumn::new(vec![], 0)
match row { PageRow::Data { .. } => .., PageRow::Group { .. } => .. }   // add `_ => ..`
Capabilities { filter: true, sort: true, ..Default::default() }         // unchanged
```

## 1.0.0-rc.9, 9 December 2026

The ninth release candidate for 1.0.0. Tree data works over a paged source that lays the tree out, a saved view keeps the selection, the pinned rows, the scroll and the rows' density, and rows come in three densities. Pin it by commit or tag.

### Added

- Row density: `GridState::set_density(Density, cx)` with `grid_core::Density` (`Compact`, `Normal`, `Comfortable`), kept by `GridViewState::density`; text and boxes sit in the middle of the row.
- Tree data over a paged source: `Capabilities::tree`, `Page::tree` with a `TreePlace { depth, children, open }` per row, answered by `MemorySource::fetch`; `PagedRow::tree`; the grid draws and opens a paged tree as over a table.
- A saved view keeps the selected ranges, the pinned rows and where the view is scrolled: `GridViewState::selection` (`RangeRef`), `pinned_top`, `pinned_bottom` and `scroll_anchor`, found again by row and column IDs; `Skipped::Selection` for a range corner or anchor that is gone.

### Changed

- `Page` has a new field, `tree`, and `Capabilities` one, `tree`; `PagedRow` one, `tree`: literals name them or end in `..Default::default()` where they can.
- A cell's text, a placeholder bar and a yes-or-no box sit in the middle of the row rather than at a fixed padding from its top (the same at the normal density).
- In a paged tree any answered cell edit fetches the shown rows again, as under a filter or sort.
- Over a paged source, a restored view's active cell is found among the rows loaded.
- `GridViewState` has new fields, `density`, `selection`, `pinned_top`, `pinned_bottom` and `scroll_anchor`: a `GridViewState` written field by field names them or ends in `..Default::default()`. Restoring a view now sets the pinned rows and the density (a view saved before has none and is normal).

## 1.0.0-rc.8, 9 December 2026

The eighth release candidate for 1.0.0. The headless pivot orders its rows by a figure as the grid does, a pivot's saved view keeps its active cell on the same group, a filtered column's title carries a mark, and hosts are told how to build one copy of the component library. Pin it by commit or tag.

### Added

- `docs/integration-pivot.md`: trees, header groups and pivots in an app, saved and restored; `INTEGRATION.md` gives the stanzas a host needs to build one copy of the component library, checked by a small host in CI (`qa/host/check.sh`).
- A filtered column's title carries a dot after it (and after its sort arrow), from a column's menu or the filter builder; `GridState::is_filtered(column)`; assistive technology hears "Filtered" as the title's description (`AccessibleNode::filtered`).
- The headless pivot orders its rows by a figure: `PivotSpec::row_order` with `PivotOrder { column, direction }`, the groups under each parent by their figure in that column, nulls last, ties in key order. A grid on an ordered pivot shows sorted by that column; `GridState::pivot_query()` carries the grid's order.
- A grid on a pivot keeps its active cell on the same group over the pivot laid out again: `GridViewState::active_pivot_row` with `PivotRowRef` (`Group(keys)`, `Totals`).

### Changed

- `GridViewState` has a new field, `active_pivot_row`: a `GridViewState` written field by field names it or ends in `..Default::default()`.
- `PivotSpec` has a new field, `row_order`: a `PivotSpec` written field by field names it or ends in `..Default::default()`.
- `AccessibleNode` has a new field, `filtered` (the struct is non-exhaustive).
- `GridState::pivot_order()` gives the figure the grid sorts by first, and `None` when it sorts first by a column of keys; before, it gave the first figure anywhere in the sort.
- `GridState::header_text` ends with " •" for a filtered column.
- The headless pivot refuses an order by the smallest or largest of a text, bytes, document or custom-value column (`Unsupported("ordering a pivot by a text figure")`; `PivotSpec::can_order_by` says which can). A source answering `DataSource::pivot` lays its rows out in the spec's `row_order`.

## 1.0.0-rc.7, 9 December 2026

The seventh release candidate for 1.0.0. It completes the pivot in the grid: a figure opened drills through to its rows, a press on a figure's title orders the row groups by it with the totals kept last, and a saved view restores over the pivot laid out again. Each grid's menu trigger has its own ID. Pin it by commit or tag.

### Added

- A pivot's rows ordered by a figure in a grid: a press on a figure's title orders the row groups under each parent, the row of totals staying last (`PIVOT_TOTALS`, a second hidden column from `PivotTable::grouped`); `GridState::pivot_order()`.
- A pivot's saved view restores over the pivot laid out again: on a grid on a pivot, `view_state()` saves open groups by keys and `set_view_state` reads them so, with columns, widths and the order by a figure; `GridState::pivot_query()` gives the query to lay the pivot out again with.
- Drill-through from a pivot's figure in a grid: Enter, F2 or a double click emits `GridEvent::DrillThrough` with a `DrillThrough` (the row group's keys, the `PivotColumn`, and the flat query whose rows make the figure); `GridState::drill_through(row, column)`.

### Changed

- A saved view of a grid on a pivot holds its open groups by keys; one saved before, holding them by row ID, restores with its groups open.
- `GridEvent` is `PartialEq` but no longer `Eq`.
- `PivotTable::grouped` gives `PIVOT_TOTALS` after `PIVOT_PARENT`, which is no longer last.
- On a grid on a pivot, a sort (from a title, the menu, `set_query` or a saved view) starts with an ascending key on `PIVOT_TOTALS`, which `GridState::query().sort` and saved views show.
- The element the grid's menu hangs from takes the view's own ID, as the component library asks of every menu trigger.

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

## Earlier releases

1.0.0-rc.3 and 1.0.0-rc.4: [`docs/changelog-1.0.0-rc.4.md`](docs/changelog-1.0.0-rc.4.md).

1.0.0-rc.2 and before: [`docs/changelog-1.0.0-rc.2.md`](docs/changelog-1.0.0-rc.2.md).
