# Changelog

## Unreleased

### Added

- A filter row under the titles with a control per column by type (`ToggleFilterRow`, `FocusFilterRow`, `GridState::set_filter_row`, `MOST_FILTER_CHARS`).
- Pages of rows in place of scrolling: `grid_core::Pages`, `MIN_PAGE_SIZE`, `MAX_PAGE_SIZE` and `PAGE_SIZES`; `GridState::set_pagination`, `pages`, `go_to_page`, `next_page`, `previous_page`, `last_page`, `set_page_size`, `page_info`, `page_count`, `paged_total`, `has_next_page` and `has_previous_page`, with first, previous, next and last buttons and the page info in the status bar. A new filter, search, sort or grouping goes back to page 1; Down and Up past a page's ends turn the page.
- A column panel beside the cells lists every column to show, hide, reorder, pin and group (`ToggleColumnPanel`), and its filter tab every column's filter (`ToggleFilterPanel`).
- Hidden and trimmed rows: `Filter::Rows` keeps rows by ID; `GridState::hide_rows`, `hide_selected_rows`, `hide_all_rows`, `show_hidden_rows`, `hidden_count`, `hidden_notice`, `hidden_stored`, `is_row_hidden`, `set_trimmed_rows` and `is_row_trimmed`; the actions `HideRows` and `ShowHiddenRows` in the cell menu, a "Show hidden rows" button in the status bar, and `Empty::AllHidden` with the same button in the empty body. Hidden rows leave navigation, copy, search, find and the aggregates and stay in the data.
- Derived columns: cells a registered function derives from other columns of the row, derived again only for the row whose input changes (`ColumnSpec::derived`, `Table::register_derived`, `DerivedEntry`, `Table::derive_failed`).
- Schema operations through the source: `Edit::AddColumn`, `MoveColumn`, `RetypeColumn` and `DeleteColumn`, `Change::ColumnAdded`, `ColumnMoved`, `Retyped` and `ColumnDeleted`, each undone by its inverse; `DataSource::preview_retype` and `RetypePreview` count what a retype converts and loses (`convert_value`, `retyped_spec`, `Edit::retype`); `Table::add_column`, `move_column`, `retype_column`, `retype_preview`, `delete_column` and `values_of`; `Capabilities::edit_columns` (the in-memory source sets it). In the view, `GridState::set_column_editing`, `can_edit_columns`, `add_column_after`, `insert_column`, `move_column_in_table`, `retype_preview`, `retype_column` and `delete_column`, the column menu's "Insert column right" (`InsertColumn`) and "Delete column" (`DeleteColumn`); the view follows by column ID. A `Capabilities` written as a literal without `..Default::default()` needs the new field.
- Filters and aggregations registered by name (`Functions`, `Table::register_filter`, `register_aggregation`, `Filter::Named`, `AggregateFn::Named`), refused by name when unknown.
- The filter builder offers an app's registered filters, with a field per parameter (`builder_set_named`).
- Search options: words and quoted phrases, whole words, exact case, regex (`SearchOptions`, `grid_query::pattern`).
- A condition and a value list on one column.
- Changes from elsewhere can be queued for the next frame and applied there as one batch, a cell set many times keeping its last value (`GridState::queue_received`, `apply_queued`, `queued`, `MOST_QUEUED`, `grid_interact::coalesce_edits`).
- Times of day: a duration column of type name `TIME_OF_DAY_TYPE` (`"time-of-day"`, a built-in type of the registry) holds a time since midnight, shown as `09:30` and read on a 24-hour or 12-hour clock (`format_time_of_day`, `display_time_of_day`, `parse_time_of_day`).
- A link column takes only links that open when typed or pasted (`grid_formats::parse_link`) and shows hosts' internationalized labels decoded (`display_link`, `readable_host`).
- A banner over the body when a paged source fails to load rows, with the reason, the tries and a "Retry" button that asks again at once (`GridState::load_failure`, `retry_loading`, `PagedRows::retry_now`).
- A progress line over the body when rows are worked out in the background for longer than `PROGRESS_DELAY` (`GridView::progress_shown`, `set_progress_delay`).
- A new-row line under the body, shown when a host asks (`GridView::set_new_row_line`), adds an empty row at the end and makes it active, so what is typed next goes in it (`GridState::add_row_at_end`); disabled on a read-only table.
- A cell changed elsewhere fades out over its flash time; with reduced motion it keeps a still mark for as long (`GridState::cell_flash`, `CellMarks::flash_left`).
- Painters registered by crates: the `CellPainter` trait (`paint`, `spoken`, `measure`, `hides_text`), `PainterColors` and `GridState::set_cell_painter`.
- The filter builder offers ends with, equals in any case and is null on text columns, and a match-case box on contains, does not contain, starts with and ends with (`TextTest`, `GridView::builder_set_text_test`, `builder_set_match_case`).
- `grid_formats::UNKNOWN_OPTION`. A multiple choice reads each option once in option order and refuses an unknown label by name; cells show it as labels joined by commas, and an index past the options as "Unknown option".
- `DescribeCell` shows the active cell's whole text in a tooltip at once; a group row's cut label shows its key and count in a tooltip.
- Borders by style rules: `GridView::set_border_rules` with `BorderRule` (a filter, the columns and the sides), held by row ID.
- A yes-or-no cell's box takes the pointing hand and a hover wash, and a link's text does too while the command key is held. Fitting a column measures what its painter draws (`Painter::measure`, `ART_FIT_REMS`).
- Rows a host's rule keeps from being selected (`GridState::set_row_selectable`, `clear_row_selectable`, `is_row_selectable`) draw a disabled row box with the not-allowed cursor and never read as selected; a held row box draws pressed, and the one the keyboard ticked shows the focus ring.
- Link cells: a text column of type name `LINK_TYPE` paints its cells as links; a command press or the `OpenLink` action (Command or Control with Alt and Enter) emits `GridEvent::OpenLink` for `http`, `https` and `mailto` links only (`grid_formats::link_target`); `AccessibleRole::Link`.
- Date-times in the view's zone (`grid_formats::format_in`, `display_in`, `parse_in`, `GridState::time_zone_minutes`): shown and typed in the filter context's offset. Durations show on a clock (`duration_text`, `1:02:03.5`) and read that form.
- An import preview and columns generated from data: `grid_formats::preview_delimited`, `ImportPreview::set_type` and `load` (a later field that does not fit is counted in `Downgrade`), `InferOptions` and `infer_column` (a bounded sample, leading zeros kept as text, choices when asked), `unique_titles`, and `table_from_records` for keyed records built in code.
- A group row's box in the column of row boxes selects every row the group holds, open or closed, and shows mixed when some are (`GridState::group_row_ids`, `group_check_state`, `toggle_group_selected`).
- A column type registry: `grid_formats::TypeRegistry` and `TypeEntry` give each type, by a stable ID, its text, parsing, filter conditions, aggregates, starting width, alignment and editability; `GridState::set_types` hands one to a grid. A column whose `type_name` is not registered shows as text and is read-only.
- `grid_formats::painted_cut`: the painted cut of a long cell no longer splits a letter from its accents or an emoji sequence.
- `GridView::set_tooltip_rule` (`CellTip`) turns a title's or cell's tooltip off or gives a host's text; tooltips go on a key, a scroll and any change to the rows, and a cut cell's is capped at the painted length.
- Choices wider than their cell end at the last whole pill with a pill counting the rest.
- Painters per column type (`Painter`): pills behind choices, references as links, and, set by a host with `GridState::set_column_painter`, progress bars and sparklines. Assistive technology hears bars as percents and boxes as checked or not; it heard `true` and `false` before.
- Starting widths by column type: a column that declares no width starts at its type's (`grid_core::type_width`; `ColumnSpec::start_width`, `ColumnSizing::start_or`), so yes-or-no, number and date columns start narrower than text and date-time columns wider. Before, every column started at 10 rems.
- A number column reads text in the form its format shows: a currency column its own symbol, thousands separators and amounts in parentheses; a percent column "25%" as 0.25.
- The body says when there are no rows, or none matches, with buttons to clear the filter and search or, when the host allows, add a row (`GridView::set_empty_text`, `GridState::empty`, `Empty`).
- Renaming a column from its header: `Edit::RenameColumn`, `Change::Renamed`, `Capabilities::rename_columns` (the in-memory source sets it) and `Table::rename_column`, titles trimmed and held to `limits::MAX_TITLE_CHARS`. `GridState::set_column_renaming` turns on the column menu's "Rename column…" (`RenameColumn`), a field over the title that renames on Enter and is let go with Escape; `GridState::rename_column`, `can_rename_column` and `is_title_pending`. A `Capabilities` written as a literal without `..Default::default()` needs the new field.
- Natural order for a text column (`ColumnSpec::natural_order`, a builder of the same name, and `natural_cmp`): runs of digits (ASCII, and the decimal digits of other scripts such as Arabic-Indic, Devanagari, Thai and full-width forms) sort as the numbers they write, "item 2" before "item 10", in sorting, groups, facets and order tests. `TextColumn::natural_ranks` and `ranks_in` give its ranks, kept apart from the default ones. The field is left out of the JSON when off.
- Text filter tests (`Compare`): `EndsWith` and `EqIgnoringCase`, ignoring case and accents, and `ContainsExact`, `StartsWithExact` and `EndsWithExact`, where case and accents count; on a choice column they test the labels. A text test looking for more than `limits::MAX_FILTER_TEXT_BYTES` (64 KiB) is refused with `SourceError::Limit`.
- Comparators registered on a table by name, and columns that sort with one or by another column's values (`Table::register_comparator`, `Comparators`, `ColumnSpec::comparator`, `ColumnSpec::sort_by`, `Table::can_sort_by`).
- `GridView::set_grid_lines(GridLines)` turns lines under rows and between columns on and off; `GridView::set_cell_borders` borders cells by a rule over row and column IDs (`CellBorders`); `GridTheme::group_lines` colors a group row's line. A `GridTheme` written as a literal without `..Default::default()` needs the new field.
- Column descriptions and tooltips: `ColumnSpec::description` (plain text, with a builder of the same name) shows under the column's full title in the component library's tooltip after its delay while the pointer rests on the title, and at once from the keyboard (`DescribeColumn`); a title cut short with no description shows whole. Descriptions are cut at `limits::MAX_DESCRIPTION_CHARS` with an ellipsis (`limits::cut_text`) and given to assistive technology as the title's description (`AccessibleNode::description`). `GridView::set_cell_tooltips` shows a cut cell's whole text the same way; `GridView::tooltip_text` says what shows.
- Row numbers: `GridState::set_row_numbers` draws a column of one-based view places before the cells, pinned at the start and as wide as the largest number; a press selects the row's cells (Shift extends, the add key adds, a drag selects a run and scrolls when held past the top or bottom) through `GridState::select_rows`, and the corner selects every cell. `AccessibleRole::RowHeader` gives each number to assistive technology, and `GridState::rows_selected_text` ("Row 42 selected") is read with the active cell. `GridView::row_number_bounds` and `drawn_row_numbers` say what was drawn.
- Rows selected by ID from an optional column of boxes before the cells (`GridState::set_row_checkboxes`), with a header box for every row the view matches, Shift runs, `CheckState`, and `AccessibleRole::CheckBox` with `AccessibleNode::checked`.
- Column sizing: `ColumnSpec::sizing` (`ColumnSizing`, with the builders `width`, `flex`, `fit_content`, `min_width` and `max_width`) makes a column fixed, flexible (a share of the width fixed columns leave) or fitted to its text, within a minimum and a maximum, in rems. `GridState::flex`, `set_flex`, `width_bounds` and `column_sizing`; `set_width` holds a width to the column's bounds and makes a flexible column fixed. `grid_layout::flex_widths` and `fit_widths` do the arithmetic.
- Fitting every column to the grid's width: `GridState::fit_to_width`, `set_fit_width` (fit again whenever the width changes) and the actions `FitAllColumns` and `KeepColumnsFitted`, also in the column menu. `GridViewState` saves `flex` (factors set over the columns' own, by column ID) and `fit_width`; both are left out when unset, so views saved before read the same.
- Sorting by several columns in the view: Shift-click on a title, or "Add to sort" and "Remove from sort" in the column menu (`AddToSort`, `RemoveFromSort`; `GridState::add_to_sort`, `add_sort_key`, `remove_from_sort`, `sort_priority`). Sorted titles end with the component library's arrow icon and, with several keys, each key's priority; assistive technology hears each title's direction and priority (`AccessibleNode::sort_priority`) and each change of the sort (`GridState::sort_announcement`). A query naming a column twice keeps its first key.
- Columns that cannot be sorted (`ColumnSpec::sortable`, refused in a query's sort by `execute` and `check`, dropped from a saved view with `Skipped::SortKey`), sorting off for a whole grid (`GridState::set_sorting_enabled`), and fixed keys that lead every sort the view sets (`GridState::set_fixed_sort`, `fixed_sort`, `can_sort`; `AccessibleNode::sort_locked`).
- A comparator's ranks for a text column are kept until a new string arrives, so sorting by it again does not compare again (`TextColumn::ranks_by`); `grid_query::comparator_faults` and `column_comparator_faults` report values a comparator orders inconsistently.
- `MemorySource` caches the rows a filter and search keep and their order apart from grouping and flattening, and runs only the stages a new query or an edit touches; `MemorySource::stage_runs` (`StageRuns`) counts them and `clear_caches` drops them. A batch of more than `limits::MAX_BATCH_EDITS` edits is refused up front, and a batch that cannot be taken back after failing reports `SourceError::Failed`.
- A table whose rows run in ID order finds a row by binary search and keeps no map from ID to position, so a removal renumbers nothing and large tables hold less.

### Changed

- Cell tooltips are on by default: a cut cell shows its whole text when the pointer rests on it (`GridView::set_cell_tooltips(false)` turns them off).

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

## Earlier releases

1.0.0-rc.13: [`docs/changelog-1.0.0-rc.13.md`](docs/changelog-1.0.0-rc.13.md).

1.0.0-rc.9 to 1.0.0-rc.12: [`docs/changelog-1.0.0-rc.12.md`](docs/changelog-1.0.0-rc.12.md).

1.0.0-rc.5 to 1.0.0-rc.8: [`docs/changelog-1.0.0-rc.8.md`](docs/changelog-1.0.0-rc.8.md).

1.0.0-rc.3 and 1.0.0-rc.4: [`docs/changelog-1.0.0-rc.4.md`](docs/changelog-1.0.0-rc.4.md).

1.0.0-rc.2 and before: [`docs/changelog-1.0.0-rc.2.md`](docs/changelog-1.0.0-rc.2.md).
