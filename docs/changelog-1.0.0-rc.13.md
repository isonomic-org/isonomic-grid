# Changelog: 1.0.0-rc.13

Moved from `CHANGELOG.md` to keep it small.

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
