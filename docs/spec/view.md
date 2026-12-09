# Isonomic Grid: Layout, rendering and interaction

## B7. Layout

- **Axes.** Rows and columns are each an axis: sizes, order, hidden items, pinned-start and pinned-end counts. Uniform sizes use arithmetic; items resized one by one on a uniform axis are kept as exceptions in sorted chunks of at most 512, each chunk with its own running sums, so memory grows with them and not with the axis, a resize writes one chunk and the chunk sums rather than every exception, and offset-to-index and index-to-offset are binary searches; the axis becomes variable once more than an eighth of its items are resized, when the exceptions would take about as much memory as a size per item; variable sizes use a prefix-sum tree for O(log n) offset-to-index and index-to-offset.
- **Regions.** Pinned columns left and right, pinned rows top and bottom, giving nine regions that scroll together on the correct axis. Multi-level column headers, a filter row, and footer rows for totals sit outside the body.
- **Viewport.** Given scroll anchor and size, layout returns the visible ranges per region plus overscan. Hit testing is arithmetic over the same model: point to (region, row, column, zone), where zone is cell, resize edge, fill handle, group toggle or header menu.
- **Spans.** Full-width rows (group headers, detail rows) and merged cells are layout entries, not special cases in the painter.
- **Sizing.** Fixed, flexible (share of free space), fit-to-content (measured over a sample plus the visible window), with minimum and maximum. Double-click on a resize edge fits the column.
- **Row heights.** Fixed by density by default, which keeps every offset arithmetic. A view may switch to automatic heights for wrapped text: rows start from an estimate, are measured when they first become visible, and scroll anchoring keeps the anchor row fixed while heights above it settle.

## B8. Rendering

- **One element.** `Grid` paints each region: backgrounds, grid lines, then cell contents clipped to their bounds, then selection and focus overlays.
- **Text cache.** A shaped line is cached by its text in a bounded cache of two generations, emptied when the font, size or colors change; a line used again moves to the newer generation and the older one is dropped when the newer fills. The cache shares each line and hands out a pointer, never a copy. A data cell's line is also kept by row ID and column for one version of the table's data, so a cell drawn again is not read or formatted again.
- **Text layers.** The cells of a band (the scrolling cells, each pinned band, the titles) do not overlap, so a band's backgrounds are painted first and then all its text in one layer, glyph by glyph, instead of a layer for each line. Scrolling reuses shaped lines, and truncation is decided at paint from the cell width. A frame shapes a bounded number of new lines and leaves the rest of the cells empty for the frames that follow.
- **Scrolling.** The element handles wheel and trackpad input itself and keeps (anchor row, offset) in 64-bit for rows and a pixel offset for columns. It implements the UI library's scrollbar interface (viewport bounds, offset, content size) over a range scaled to fit 32-bit pixels, so the standard scrollbars, their dragging and their auto-hide work unchanged.
- **Painters.** Each column type paints its cells. Built-in painters cover text with truncation, numbers with alignment, checkboxes, choice pills, links, dates, progress bars and sparklines.

```rust
pub trait CellPainter: 'static {
    fn paint(&self, cell: &CellPaint<'_>, window: &mut Window, cx: &mut App);
    fn measure(&self, cell: &CellMeasure<'_>) -> Option<Size<Pixels>> { None }
    fn widget(&self, cell: &CellCx<'_>) -> Option<AnyElement> { None }   // live component, opt-in
}
```

The signatures show the shape, not the final API.

- **Live widgets.** A column may ask for real components. They are created only for hovered, focused or always-live cells inside the viewport, and are capped. A third-party type's widget is an Isonomic View bound to the cell's value.
- **Editor overlay.** Editing draws the cell's line of text in place, with a caret, and the column type's picker under the cell, made of Isonomic UI parts: a list of the choices that match for a choice column, a month of days for a date. In a date editor whose text names no day, such as an empty cell's, Up or Down goes to the host's day (the one the month marks), and Page Up or Page Down a month from it; from a day, they step a day or a month. The editor is held on its row and column by ID: it follows them through a sort or a move, and closes, changing nothing, when a change from the view or from elsewhere filters out, deletes or hides them. Over a paged source, an editor whose row is not loaded after the change (a new query, or its rows dropped from memory while scrolling) stays open, keeping its text and its row and column IDs, and is not drawn; when the row is loaded again it is back on it, wherever the row now is. It closes, changing nothing, only when the row is known to be gone: the source reports it deleted, or every row of the query is loaded (the count is exact and none is a placeholder) and it is not among them; its column hidden closes it too. A commit while the row is not loaded sends nothing: it is refused with `GridEvent::Refused` and the reason "the row being edited is not loaded", written under the editor, which stays open; a commit always finds its row by ID, never by where the row was. A yes-or-no cell is painted as a box and flipped in place, with no editor. The reason a commit was refused is written under the cell. A pick is editor text, parsed and checked like typed text.
- **Chrome** (header cells, menus, filter popovers, tool panels, status bar, context menus, scrollbars) is ordinary Isonomic UI.
- **Styling.** Row and cell styles come from rules (`when predicate, apply style token`), which also drive conditional formatting. Density presets map to the design language's control heights.
- **Change flashes and skeletons** are painter states, honoring reduced motion. As built, a row of a paged source that is not loaded paints a still bar in each cell, with no motion.

## B9. Interaction

- **Selection.** An active cell plus any number of rectangular ranges; whole-row and whole-column selection; select all. Stored by row ID and column ID, so it survives sorting and filtering. On a windowed source, select-all is stored as "every row matching the query, except these", and a range is stored by its two corner keys; rows that are not loaded are never enumerated. A checkbox column is optional.
- **Bulk actions on rows that are not loaded.** Copy and export stream the selection from the source with a progress indicator and the limits in B19. Edits and fills over such a selection are sent to the source as one predicate-based edit when it declares that capability, and are refused otherwise. As built over a paged source: select-all selects every position laid out, and a copy whose range holds rows not loaded fetches them in pages (`GridState::copy_cells_with`) and writes the clipboard once all are in, all or nothing: a page refused, more bytes than the cache's budget or the rows changing meanwhile copies nothing and emits `Refused("could not copy: …")`. Past the export limit or `PagedConfig::max_gather_rows` the first rows are copied and a `Notice` says so. `export_text_with` does the same for every row of the query, the export saying when it was cut short. No progress indicator is drawn. No source declares predicate-based edits yet, so clear, cut, fill and paste over a range that holds rows not loaded are refused with "cannot clear rows that are not loaded" (cut, fill, paste over), and nothing is sent.
- **Keyboard.** Arrows move; Shift extends; Command-arrow jumps to the edge of data; Tab and Enter move and commit; Page Up / Down, Home / End; typing starts an edit; F2 or Enter edits in place; Escape cancels; Space toggles checkboxes; Delete clears.
- **Editing.** Per-type editors, validation with inline errors, commit and cancel, read-only columns and cells. Every edit is a transaction on an undo stack (edits, pastes, fills, row adds and deletes, reorders). Rows deleted or moved come back where they were: a deleted row's change names the row that followed it, and a restore goes before that row. Over a paged source this holds too: a row step is what the source answered, undo and redo send the inverse through the source, and a row step whose batch is unanswered is refused ("could not undo: the source has not answered the last change to rows yet"), nothing sent. A refused undo or redo is reported ("could not undo: …") and the step stays to try again. A read-only table (its source takes no edits, or every column is read-only) refuses adding, deleting and filling rows with `GridEvent::Refused` and the reason "the table is read-only", from the keys and the state's calls; the fill handle is not drawn, and the menu shows its insert, delete and fill entries disabled. A table with only some read-only columns adds, deletes and fills rows as any other. A cell edit to a read-only column or cell is refused ("the column is read-only", "the cell is read-only"). Cell edits on a read-only table change nothing: no editor opens, clearing and cutting pass over its cells (cutting still copies), and a paste writes nothing, or is refused by a source that takes no edits.
- **Changes from elsewhere.** The host passes them in with its clock in milliseconds; they are not steps of the view's undo. Changed cells and added or moved rows flash for a set time (zero for reduced motion) and the host's clock, not a timer, ends the flash. Marks for pending and failed edits are held by row ID beside the flashes.
- **Fill handle.** Drag to copy or continue a series (numbers, dates, patterns). The cell the held handle points at is held by its row's ID: when the rows change under the drag (a sort, a filter, a change from elsewhere) it moves with its row, and if the row is gone it points nowhere, outlining nothing, until the pointer moves.
- **Clipboard.** The framework clipboard carries text with attached metadata, images and file paths; it has no HTML flavor. Copy writes tab-separated text with the typed payload attached as metadata on that entry. Paste reads the typed payload when present, otherwise parses the text; it maps the block onto the selection, parses through each column's type, reports rejects, and is one undo step. An HTML table flavor, for spreadsheets that prefer it, depends on a clipboard request to Isonomic UI shared with the editor.
- **Columns.** Resize, reorder by drag, hide, pin left or right, fit, all from the header and a column menu; a column tool panel lists everything.
- **Rows.** Reorder by drag when the view is unsorted; add and delete; expand groups and detail rows. The drag starts on a handle beside the active row and takes every row the selection touches; a line between rows shows where they would go, held past the top or bottom the grid scrolls as a range drag does, Escape lets go, and letting go is one step of undo, with the selection kept on the rows by ID. A move that leaves the rows in place is not made. Moves are refused, with the reason, in a sorted or grouped view, on a read-only table (its source takes no edits or every column is read-only) and over a paged source when the row the moved rows would go above is not loaded, or when they would go past the last row while the count is not exact. The line is drawn on the edge of the row under the pointer, so beside pinned rows it shows where the rows land; where a pinned band meets rows scrolled away from it, the band's edge is the gap beside the first or last row drawn, from either side, and the place is found again on release from the pointer and the rows as they are then.
- **Filtering UI.** A per-column menu chosen by type (text contains, number ranges, date presets, a checklist of values with counts), a filter builder for nested AND / OR, a quick-filter box, and find-in-grid with next and previous. As built, the quick-filter box (the search bar) and the find bar open in a strip above the header, side by side at its right end; while either is open the header and cells start below the strip, so neither bar covers a cell. When the strip appears, an active cell that was in view is scrolled back into view below it; the strip stays while either bar is open, and the cells take it back when both are closed. The filter menu and the filter builder scroll the part holding the keyboard focus into view as the focus moves; the menu's checklist keeps four rows, measured from the small text's line height and the extra small spacing, before the whole menu scrolls. Over a paged source the checklist's values and counts are asked of the source over every row of the query (`GridState::facet_lookup`); until they arrive the menu says "Loading values…" in place of the list, and asks again when the needle changes. A source that does not list values gets no checklist: the menu says why, and the other conditions work as before. Find over a paged source asks the source for the next or previous match over every row, loaded or not; the bar says "Finding…" until it answers, then the active cell goes to the match, held by its row ID, the view scrolls there and the row is fetched. The count comes from the source too. An answer for a query the view no longer has is dropped. Over a source that does not find, the loaded rows are looked through and the bar says so ("3 of 12 in loaded rows").
- **Status bar.** Count, sum, average, minimum and maximum of the current selection; row totals; filter state. The figures take the format of the one column selected; durations show as durations, and a selection mixing durations with other numbers shows its count only.

## B10. Grouping, aggregation, tree data, pivot

- **Grouping.** By one or more columns; group rows are full-width or sit in an auto group column; expansion state is part of the query. Over a paged source (as built) the group rows and each open group's rows are fetched by path of keys (B5); a group row shows its key in the grouped column's format and its count, as on a table, and opening or closing it fetches or drops its rows.
- **Aggregation.** Sum, average, count, distinct count, minimum, maximum, first, last, plus registered functions; shown in group rows, footer rows and a grand total. As built, a group row's cell in a column the query aggregates shows each aggregate over that column, named, in the column's format ("Sum 1,250 · Max 90"); its first cell runs up to the first such cell. A copy of a group row carries its key and count, not its figures. `GridState::aggregate_text` and `total_text` give each figure in its column's format (durations as durations, counts plainly), the same over a table and a paged source, whose figures come from the source.
- **Tree data.** Rows with a parent reference or a path render as an expandable hierarchy.
- **Master / detail.** A row expands to a full-width detail region that hosts any element, including another grid.
- **Pivot.** Row fields, column fields, value fields and filters; generated column groups; subtotals and grand totals; drill-through from a value to its source rows. The pivot reads the same snapshot as the flat view and never changes the rows.

## B11. View state

`GridViewState` is serializable: column order, widths, visibility and pinning, the `ViewQuery`, density, and optionally selection and scroll anchor. An app saves several per table as named views. State changes emit events so an app can persist them.

Built: the shown columns in order with their widths (a column not listed is hidden), the pinned columns, the `ViewQuery`, the column filters and the filter builder's tree apart from the query's filter they make, and the active cell by row ID and column ID. Every field has a default, so views saved by another version read. Restoring is against the table as it is then and never refuses: what no longer fits (a lost column, a filter of the wrong type, a row that is gone) is left out and listed; a query that does not run keeps only its filter, and if that does not run either, every filter part dropped is listed. Resizing and pinning emit `ColumnsChanged`, as moving, hiding and showing do. Density, the rest of the selection and the scroll anchor are not saved yet.

A new query is checked against the data before the view takes it. `GridState::set_query` and `GridState::group_by` run the query first; one the data cannot answer (for example, one that sorts, filters or groups by a column the table lacks) is refused with `GridEvent::Refused`, saying why, and the view keeps its earlier query and rows, as it does for a refused filter.

## B15. Accessibility and languages

Accessibility in this framework is attached to elements, and a drawn surface has none. So the grid adds a **semantic shadow** built from the UI library's unstyled table parts, which paint nothing:

- a table with the total row and column counts;
- one row element per visible row, with its one-based index and a name made of its cell labels (from each column type's formatter), plus selected and expanded states;
- for the **active row only**, one element per visible cell with its column index and label, and one per visible header cell.

That is about one hundred elements for a full window, small enough to build every frame, so it does not depend on detecting assistive technology. Moving the active cell moves the cell elements. Sort, filter and edit results are announced.

Keyboard operation is complete without a pointer. Right-to-left layout mirrors pinning and alignment. Number, date and currency formats follow the locale. Roles and keyboard start at M1; a full screen-reader pass is an M6 exit criterion.

## B16. Performance budgets

Budgets are for an Intel Mac, release build, one million rows unless stated. The "measured" column is the scratch benchmark on a 2-core 2.1 GHz Linux machine: single operations in isolation, not the full pipeline.

| Measure | Budget | Measured in isolation |
|---|---|---|
| Frame time while scrolling, about 2,500 visible cells | under 6 ms; 60 fps held | **Met on the Intel Mac for scrolling:** 5.4 to 5.8 ms at 2,496 cells on the default backend, 5.2 ms on the faster one, for the grid's share before the renderer and without the semantic shadow, which is not built. A scrollbar drag that shows a new screen every frame is 7.0 to 7.2 ms on the default backend. 3.7 to 3.9 ms on the Linux machine. See `docs/status.md` |
| Open 1 million rows by 50 columns (memory) to first frame | under 100 ms after load | n/a |
| Sort by one numeric key | under 150 ms, off the main thread | 51 ms |
| Sort by two keys | under 200 ms | 68 ms |
| First sort of a text column by collation (250,000 distinct values) | under 1.5 s, with progress, old order kept | 1,071 ms |
| Later sorts of the same text column | under 150 ms | an integer sort, about 50 ms |
| Filter, numeric predicate | under 50 ms | 5.8 ms |
| Filter, text contains | under 150 ms | 16 to 69 ms |
| Group by one column with two aggregates | under 150 ms | 2.5 to 49 ms |
| Pivot with one row field and one column field | under 250 ms | 2.8 ms |
| Height index update or lookup | under 1 µs | 83 ns |
| Apply 10,000 live updates per second | no dropped frames | n/a |
| Windowed source, 100 million rows | scroll and jump stay exact (rule 7) | n/a |
| Memory, 1 million rows by 20 mixed columns | under 400 MB | n/a |

CI enforces deterministic counters (cells painted per frame, text shapes per frame, shadow elements per frame, pipeline stages re-run per change), not timings. Timings come from `cargo xtask report` and go in `docs/status.md`.
