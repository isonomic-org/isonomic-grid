# Changelog

## Unreleased

### Added

- Painters per column type (`Painter`): pills behind choices, references as links, and, set by a host with `GridState::set_column_painter`, progress bars and sparklines. Assistive technology hears bars as percents and boxes as checked or not; it heard `true` and `false` before.
- Starting widths by column type: a column that declares no width starts at its type's (`grid_core::type_width`; `ColumnSpec::start_width`, `ColumnSizing::start_or`), so yes-or-no, number and date columns start narrower than text and date-time columns wider. Before, every column started at 10 rems.
- The body says when there are no rows, or none matches, with buttons to clear the filter and search or, when the host allows, add a row (`GridView::set_empty_text`, `GridState::empty`, `Empty`).
- Renaming a column from its header: `Edit::RenameColumn`, `Change::Renamed`, `Capabilities::rename_columns` (the in-memory source sets it) and `Table::rename_column`, titles trimmed and held to `limits::MAX_TITLE_CHARS`. `GridState::set_column_renaming` turns on the column menu's "Rename column…" (`RenameColumn`), a field over the title that renames on Enter and is let go with Escape; `GridState::rename_column`, `can_rename_column` and `is_title_pending`. A `Capabilities` written as a literal without `..Default::default()` needs the new field.
- `GridView::set_grid_lines(GridLines)` turns lines under rows and between columns on and off; `GridView::set_cell_borders` borders cells by a rule over row and column IDs (`CellBorders`); `GridTheme::group_lines` colors a group row's line. A `GridTheme` written as a literal without `..Default::default()` needs the new field.
- Column descriptions and tooltips: `ColumnSpec::description` (plain text, with a builder of the same name) shows under the column's full title in the component library's tooltip after its delay while the pointer rests on the title, and at once from the keyboard (`DescribeColumn`); a title cut short with no description shows whole. Descriptions are cut at `limits::MAX_DESCRIPTION_CHARS` with an ellipsis (`limits::cut_text`) and given to assistive technology as the title's description (`AccessibleNode::description`). `GridView::set_cell_tooltips` shows a cut cell's whole text the same way; `GridView::tooltip_text` says what shows.
- Row numbers: `GridState::set_row_numbers` draws a column of one-based view places before the cells, pinned at the start and as wide as the largest number; a press selects the row's cells (Shift extends, the add key adds, a drag selects a run and scrolls when held past the top or bottom) through `GridState::select_rows`, and the corner selects every cell. `AccessibleRole::RowHeader` gives each number to assistive technology, and `GridState::rows_selected_text` ("Row 42 selected") is read with the active cell. `GridView::row_number_bounds` and `drawn_row_numbers` say what was drawn.
- Rows selected by ID from an optional column of boxes before the cells (`GridState::set_row_checkboxes`), with a header box for every row the view matches, Shift runs, `CheckState`, and `AccessibleRole::CheckBox` with `AccessibleNode::checked`.
- Column sizing: `ColumnSpec::sizing` (`ColumnSizing`, with the builders `width`, `flex`, `fit_content`, `min_width` and `max_width`) makes a column fixed, flexible (a share of the width fixed columns leave) or fitted to its text, within a minimum and a maximum, in rems. `GridState::flex`, `set_flex`, `width_bounds` and `column_sizing`; `set_width` holds a width to the column's bounds and makes a flexible column fixed. `grid_layout::flex_widths` and `fit_widths` do the arithmetic.
- Fitting every column to the grid's width: `GridState::fit_to_width`, `set_fit_width` (fit again whenever the width changes) and the actions `FitAllColumns` and `KeepColumnsFitted`, also in the column menu. `GridViewState` saves `flex` (factors set over the columns' own, by column ID) and `fit_width`; both are left out when unset, so views saved before read the same.
- Sorting by several columns in the view: Shift-click on a title, or "Add to sort" and "Remove from sort" in the column menu (`AddToSort`, `RemoveFromSort`; `GridState::add_to_sort`, `add_sort_key`, `remove_from_sort`, `sort_priority`). Sorted titles end with the component library's arrow icon and, with several keys, each key's priority; assistive technology hears each title's direction and priority (`AccessibleNode::sort_priority`) and each change of the sort (`GridState::sort_announcement`). A query naming a column twice keeps its first key.
- Columns that cannot be sorted (`ColumnSpec::sortable`, refused in a query's sort by `execute` and `check`, dropped from a saved view with `Skipped::SortKey`), sorting off for a whole grid (`GridState::set_sorting_enabled`), and fixed keys that lead every sort the view sets (`GridState::set_fixed_sort`, `fixed_sort`, `can_sort`; `AccessibleNode::sort_locked`).

## 1.0.0, 13 December 2026

The first stable release. Its code is that of 1.0.0-rc.15; from here the crates follow semantic versioning as `README.md` (Stability) says, and saved views written by 1.0.0 read in every later 1.x. Take it by the tag `v1.0.0`. `docs/release-notes-1.0.0.md` says what 1.0 holds, what it promises and what it leaves for later.

## 1.0.0-rc.15, 10 December 2026

The fifteenth release candidate for 1.0.0. Column types, filters, comparisons and aggregates may gain variants after 1.0, so later versions can add column types and named filters and aggregates without a break; `ColumnSpec::type_name` is reserved for a registered type. Pin it by commit or tag.

### Breaking

- `ColumnType`, `Filter`, `Compare` and `AggregateFn` are `#[non_exhaustive]`. Before, a `match` on one of them could list its variants and nothing else. Now it must end with a wildcard arm (`_ => ...`), since a later version may add column types and named filters and aggregates. Building a value, naming a variant and matching with a wildcard are unchanged, so only an exhaustive `match` in a host breaks. A host implementing `DataSource` refuses a filter, compare or aggregate it does not know with a `SourceError` (for example `SourceError::Unsupported("this filter")`) rather than ignoring it.

### Added

- `ColumnSpec::type_name` names the registered type a `ColumnType::Custom` column holds, set with the `type_name` builder. It is `None` from `ColumnSpec::new` and in a column saved without it; a later version looks it up in a registry, and until then it is only kept.

## 1.0.0-rc.14, 9 December 2026

The fourteenth release candidate for 1.0.0. It readies the public API for 1.0: five enums that may gain variants are non-exhaustive, a Stability section says what 1.0 promises, the main entry points carry examples that run, and a performance baseline measures scroll, sort and edit. A big table's rows keep up with fast edits. Pin it by commit or tag.

### Breaking

- `DatePreset`, `Move`, `Hit`, `ViewRow` and `Mark` are `#[non_exhaustive]`. Before, a `match` on one of them could list its variants and nothing else. Now it must end with a wildcard arm (`_ => ...`), since a later version may add variants. Building a value, naming a variant and matching with a wildcard are unchanged, so only an exhaustive `match` in a host breaks.

### Added

- A performance baseline for 1.0 (`docs/perf-baseline.md`): `cargo xtask perf` times a frame's reading of the visible cells, sorts by an integer and a text column, a cell edit and a 1,000-cell paste and fill with their undo, each followed by the view worked out again, at 100,000 and 1,000,000 rows, and gives each median as a ratio to a reference pass measured in the same run (summing 1,000,000 integers in a plain vector). The `frames` example gives its means as ratios to the same reference. The example's tests check its counters, not times.
- Examples that run as tests on `Table`, `ViewQuery`, `PagedSource`, `GridViewState`, `MemorySource`, `DelayedSource`, `GridState::new`, `GridState::paged`, `GridView::new` and `GridTheme`; the view's run in a headless window.
- A Stability section in `README.md`: what 1.0 promises and what it does not.
- A saved view as this version writes it, kept in the tests, so a later version that reads it differently fails them.

### Fixed

- Over a big table, edits faster than a run of the query start it again twice at most; then it ends over the table it began with, its rows are shown in step with the table, and it runs again, so the rows are never held back for good.
- `row_move_refusal` gives the lasting reason first: a read-only table says so before "rows cannot be moved while they are being worked out", and so does a sorted, grouped or tree view.
- `GridView::header_point` gives the middle of the column's title with no rows too, and `None` for a column not in view; it used the first row's cell, and the grid's left edge without one.
- Over a paged source, a cell of a row not loaded when its edit was sent shows the edit once its row loads, pending until the source answers, and a refused one stays marked failed with the value refused until dismissed, as a loaded cell does. Before, it showed what the source held, and a refusal left no failed mark.
- A gather whose pages come back out of order keeps the request of the page that found the end with that end.

### Changed

- `GridView::header_point` returns `None` for a column with no part in view; scroll it into view first.
- The component library is at 94ece24, past the removal of its former component names (none of which the grid used). Hosts move both revisions in their stanzas, as `INTEGRATION.md` says.
- `GridView::painted_cells`, `take_line_counts`, `take_line_peak` and `deferred_lines`, which count what the renderer shaped and painted for timing it, are hidden from the documentation and not covered by the stability promise. They still work.
- `grid_layout::SumsBox`, the opaque prefix sums inside `Axis::Variable`, is hidden from the documentation.
- `GridState::marks_mut` is hidden from the documentation and not covered by the stability promise: marks changed through it fall out of step with the edits the grid sent. Save through `send_changes` and `settle_changes`.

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

## Earlier releases

1.0.0-rc.5 to 1.0.0-rc.8: [`docs/changelog-1.0.0-rc.8.md`](docs/changelog-1.0.0-rc.8.md).

1.0.0-rc.3 and 1.0.0-rc.4: [`docs/changelog-1.0.0-rc.4.md`](docs/changelog-1.0.0-rc.4.md).

1.0.0-rc.2 and before: [`docs/changelog-1.0.0-rc.2.md`](docs/changelog-1.0.0-rc.2.md).
