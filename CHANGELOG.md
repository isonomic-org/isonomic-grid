# Changelog

## Unreleased

### Added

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

- In a grouped paged view, data rows not wanted are let go past the byte budget as well as the row budget; the levels of a group that vanished from the source go with it; a group of groups opens in one step instead of shifting its rows as each level under it arrives; and laying out many open groups no longer takes time in the square of their number.
- On a paged grid, find found nothing and the filter menu's checklist was empty; both now work over every row of the query, loaded or not. A paste over placeholder rows no longer lands its lines on the loaded rows after them.
- A row whose only field is empty is written as `""`, so a one-column copy, export or paste with an empty cell keeps every row in its place (#37). `read_delimited` reads a blank line in one-column text as an empty field, as import does, and a paste keeps a last row that is empty; a blank last line is still dropped. Other programs receive a copied empty cell as `""`.
- A decimal with more than 28 places reads back from its plain text, so it survives copy, paste, the typed clipboard payload and import; any scale up to 255 whose digits fit the 128-bit mantissa is read (#59).

## 1.0.0-rc.2, 9 December 2026

The second release candidate for 1.0.0, for apps to integrate against. This section also holds what 1.0.0-rc.1 (8 December) brought, as that tag had no section of its own; the version number goes from `1.0.0` at 1.0.0-rc.1 to `1.0.0-rc.2`, so pin this release by commit or tag, not by a `1` requirement.

Since 1.0.0-rc.1:

- Changes callers may notice: text wider than the column limit is refused instead of cut (`Table::try_new`, `try_with_limits`), and import makes a column for every field; sum and average of choice, date, date-time and yes-or-no columns are empty instead of adding up positions or day counts; "contains" and "starts with" on a choice column match its labels; integers, references and floats compare exactly everywhere; the selection summary counts durations.
- A read-only table refuses adding, deleting and filling rows; the filter menu and the filter builder stay inside the window; the search and find bars cover no cell; a fill drag and an open editor stay on their row.
- Imported amounts keep their written places, long integers stay exact, generated column titles are unique and every date reads back from its plain form; an oversized typed clipboard payload is refused while it is read.

### Added

- `GridView::drawn_check`: whether the last frame drew a cell as a yes-or-no box, and whether it was checked.
- `Table::try_new` and `Table::try_with_limits`, which refuse a schema past the column limit with `SourceError::Limit("columns")`.
- Dragging rows: a handle beside the active row moves the selected rows to a line drawn between rows, scrolling when held past an edge, as one step of undo; Escape lets go. `GridState::is_read_only`, `row_move_refusal` and `moves_nothing`.
- The typed clipboard payload. Copy and cut put, beside the tab-separated text, the copied values with their columns' types, formats and choices; a paste prefers them when they were copied with the text on the clipboard, so durations, decimals, empty text and choices whose labels hold `;` come back exactly, and choices go by label into another grid. `grid_formats::Clip`, `ClipColumn`, `ClipError`, `clip_value`, `clip_edits` and `Pasted`; `GridState::copy_cells` (a `Copied`), `paste` and `paste_clip`.
- `grid_formats::import_delimited_with` and `ImportOptions`: import into declared columns (IDs, types, formats, choices, rules), each found by position or by header, with types inferred where asked, text with or without a header line, and an `ImportError` that says what is wrong.
- Rows that live elsewhere. `grid_core::PagedSource` is the data source contract for a source that answers later: `start` a `SourceRequest` (a fetch or a batch of edits) under a `RequestId`, `poll` the `SourceReply`s. `grid_core::Immediate` makes any `DataSource` one.
- `grid_query::PagedRows`: the window over a paged source. It fetches the rows shown and a margin in blocks, keeps them up to a budget of rows and bytes (`PagedConfig`), lays out exact, lower-bound and unknown row counts, sends edits all or nothing and puts refused ones back. `grid_query::DelayedSource` answers after a delay on a clock a test moves.
- `GridState::paged` and `paged_with`: a grid over a `PagedSource`, with `poll_source`, `row_total`, `is_row_loaded`, `is_loading`, `is_paged` and `reload`. Rows not loaded draw as placeholders; sort, filter and search are run by the source; edits are pending until it answers. `INTEGRATION.md` has the steps and `examples/paged.rs` a source of ten million rows.
- `GridViewState` (in `grid-core`), with `GridState::view_state` and `set_view_state`: the shown columns with their widths, the pinned columns, the query, the filters and the active cell, saved and restored; a restore lists what it left out as `Skipped`.
- `GridState::send_changes` and `settle_changes`, for a store that answers later: the cells sent are pending, and a refusal marks them failed with the reason and puts rows back. `dismiss_failure`, `dismiss_failures`, `failure`, `active_failure` and `unsaved`; the `DismissFailure` action and "Put back the saved value" in the cell menu; "Not saved: reason" in the status bar.
- `CellMarks::failed_cells` and `unanswered`.
- `EditLog::clear`.
- `CellMarks::replaced`, for values from elsewhere that replace what was sent for a cell, and `CellMarks::edited`, for a cell changed here and not sent yet.

### Changed

- The fill handle is not drawn on a read-only table.
- A held fill handle and the open editor are held by row ID: through a sort or filter they stay on their row; the handle points nowhere and the editor closes, changing nothing, when the row is gone or, for the editor, the column is hidden.
- Opening the search or find bar keeps an active cell that was in view in view below the strip.
- The filter builder scrolls the line holding the keyboard focus into view.
- The filter menu's checklist keeps four rows measured from the theme's text and spacing.
- Up or Down in the editor of an empty date gives today instead of tomorrow.
- `grid_core::compare` orders a reference against a float, an integer or any other whole number exactly, reading the reference as unsigned, as the filters do; it used to call them equal. `Value::as_whole` gives a reference's number.
- The selection summary counts durations among the numbers, as the column sums and averages do.
- A column title import makes from a position (`Column 3`) never repeats another column's title: it takes the first free `Column 3 2`, `Column 3 3` and so on.
- A typed clipboard payload with more columns or rows than its caps is refused as soon as reading reaches past them, not after the whole payload is read.
- `ImportError::NoField` says its position counts from 0.
- A grid over a paged source whose schema is past the column limit shows no column and reports the refusal on the first `poll_source`, instead of cutting the columns.
- Import makes a column for every field of the widest line, titling one past the header by its position; a blank line in text one column wide is a row with an empty cell, so a one-column file ending in a blank line gains an empty last row. Text wider than the column limit is refused instead of cut (`SourceError::Limit("columns")`, or `ImportError::TooManyColumns` from `import_delimited_with` with no columns given).
- Type inference makes a column with an integer too long for 64 bits a decimal (or text), not a float, and keeps `nan`, `inf` and `Infinity` as text.
- The plain form of a date or date-time whose year is outside 0 to 9999 has a sign and at least four digits, and reads back.
- On a read-only table, adding, deleting and filling rows are refused with the reason, from the keys, the state's calls and the fill handle, as moving rows is; the menu shows those entries disabled.
- `GridState::move_rows`, and the keys that move rows, refuse on a read-only table and, over a paged source, next to a row not loaded yet or past the last row while the count is not exact; a move that leaves the rows in place is not made and is no step of undo.
- Escape lets go of a held fill handle without filling.
- Resizing a column and pinning columns emit `GridEvent::ColumnsChanged`.
- `ViewQuery` reads with fields missing, each at its default.
- A value given to `receive` becomes what the store holds for its cell: it clears a failure there, and answers to batches sent before it no longer mark the cell or change what dismissal puts back.
- `CellMarks::settle` leaves no failure on a cell a later ticket also set, and the value dismissal puts back is the one the source holds, in any order of answers. A failure dismissed while earlier batches over the cell are unanswered leaves the cell pending, and `settle` returns the edits that give it the value of one of them saved later.
- Column widths set or restored are at most 500 rems.
- `GridState::take_changes` drops the pending and failed marks of the cells it hands over: the host saves them without a ticket, so answers to batches sent before them no longer mark or change those cells.
- Resizing an item of a uniform `Axis` keeps it uniform, with the item as an exception (`grid_layout::Resized`); the axis becomes variable once more than an eighth of its items are resized. `Axis::Uniform` gains a `resized` field: build the variant with `Axis::uniform`.

### Fixed

- A percentage too large for the arithmetic shows as a percent, not as the plain number.
- `CellRange::cell_count` no longer overflows over a range of every position.
- `micros_from_datetime` gives `None` instead of overflowing at the ends of the range.
- Sum and average of a choice, date, date-time or yes-or-no column are empty (null), as for text, instead of adding up option positions, day counts or ticks.
- Filters compare an integer with a float exactly: 2^53 + 1 no longer equals the float 2^53, on integer columns and on float columns. `grid_core::compare_whole_float`, and `Value::as_whole`.
- "Less than", "greater than" and the other order tests on a text column take about as long as "equal to": the text is placed among the column's ranked distinct values once, instead of each row's text being compared.
- "Contains" and "starts with" on a choice column match the rows whose option label holds the text, ignoring case and accents as search does, instead of matching nothing.
- The search and find bars open in a strip above the header, and the cells start below it, so no cell, the first row's last ones included, is hidden under a bar.
- Imported amounts show the decimal places they were written with: a float column whose fields write places gets a fixed-places format with as many as the field that writes the most (`1250.50`, `89.90`). The values, their order and their plain export are unchanged. `grid_formats::infer_format`.
- The column filter menu and the filter builder stay inside the window. Opened from a column near the right edge, the menu is shifted left; in a short window each is at most as tall as the room it has and scrolls, the checklist and the builder's conditions first, so every value and condition can be reached. The menu opens above its header when there is more room there, and the part holding the keyboard focus is scrolled into view.
- `GridState::set_cell_text` no longer writes into a read-only column; it is refused with "the column is read-only".
- The menu a secondary click opens stays inside the window: in a window shorter than the menu it is as tall as the window allows and scrolls, so every entry can be reached.
- Row counts in the status bar are grouped by thousands: "14,225 of 100,000 rows".
- On a paged grid, moved rows went to the end of the source instead of where they were moved to.
- Inserts are refused with `SourceError::Limit("row IDs")` once row IDs run out, instead of panicking or using an ID twice; restoring `RowId(u64::MAX)` is refused (#34, #35).
- A page range whose start is past its end is empty, and a page after a row with a very large limit runs to the end; both panicked.
- A date-time offset longer than two digits, with minutes past 59 or beyond 18:00 is a parse error; a long one panicked (#36).
- A checklist filter (`Filter::OneOf`) tests each row once, however many values it holds.
- Groups listed in an `Expansion` are looked up by hash, so many open or closed groups no longer cost time that grows with their square (`grid_core::OpenGroups`).
- A column whose ID an earlier column has is renamed to the first free ID of `a 2`, `a 3` and so on; before, it could not be named.
- A closed group whose key is not-a-number opens again.
- `GridState::set_query` and `GridState::group_by` refuse a query naming a column the table lacks with `GridEvent::Refused` and keep the view; before, the grid went empty without a word.

## 1.0.0

The first version apps integrate against. See `INTEGRATION.md`.

- Every public item of every crate is documented, and each crate's front page has an example that runs as a test.
- `GridState::take_changes` hands the host what the view changed since the last call (edits, pastes, fills, rows, undo and redo), leaving out changes given to `receive`.
- `examples/demo.rs` in `grid-gpui` loads data, sorts, filters, selects, edits, undoes and takes the changes; `cargo test` runs its steps.
- The crates declare their repository, readme, keywords and the oldest toolchain they are checked with (Rust 1.98).
