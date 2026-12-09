# Isonomic Grid: Layout and rendering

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
- **Styling.** Row and cell styles come from rules (`when predicate, apply style token`), which also drive conditional formatting. Density presets are fixed row paddings in rems. As built, a host gives one grid colors of its own over the component library's theme with `GridView::set_theme(GridTheme { .. })`: background, text, title text and background, lines, selection, the active cell (outline, caret, fill and row handles), the refused-edit rule, hover and press washes, changed and pending cells, group rows, and stripes behind every second row; each color left out is the library theme's and follows it. The library parts the grid opens (menus, bars, editors' pickers, status bar) keep the library's theme. Rules that style rows and cells by predicate are not built.
- **Change flashes and skeletons** are painter states, honoring reduced motion. As built, a row of a paged source that is not loaded paints a still bar in each cell, with no motion.

## B10. Grouping, aggregation, tree data, pivot

- **Grouping.** By one or more columns; group rows are full-width or sit in an auto group column; expansion state is part of the query. Over a paged source (as built) the group rows and each open group's rows are fetched by path of keys (B5); a group row shows its key in the grouped column's format and its count, as on a table, and opening or closing it fetches or drops its rows.
- **Aggregation.** Sum, average, count, distinct count, minimum, maximum, first, last, plus registered functions; shown in group rows, footer rows and a grand total. As built, a group row's cell in a column the query aggregates shows each aggregate over that column, named, in the column's format ("Sum 1,250 · Max 90"); its first cell runs up to the first such cell. A copy of a group row carries its key and count, not its figures. `GridState::aggregate_text` and `total_text` give each figure in its column's format (durations as durations, counts plainly), the same over a table and a paged source, whose figures come from the source.
- **Tree data.** As built, `ViewQuery::tree` names a column of references holding each row's parent; each row follows its parent, siblings in the query's sort; a missing, self or looping parent makes a root; kept rows bring their ancestors, uncounted. A row is open while `[Value::Ref(id)]` is in the expansion; `ViewResult::tree` gives each row's children. Not grouped, nor paged yet. The view indents the first cell; its arrow, or Alt+Right and Alt+Left, opens and closes a row.
- **Master / detail.** A row expands to a full-width detail region that hosts any element, including another grid. As built, `GridState::set_detail_rems` gives rows a band of one height and `GridView::set_detail` draws the host's element in it, opened and closed by row ID. A row that can show a band (a loaded data row that is not pinned, while rows have bands) has an arrow at the start of its first cell (none where that cell is a yes-or-no box; the band then opens by key), ▸ closed and ▾ open, drawn hollow (▹ ▿) before a tree's or pivot's own arrow; a press on it, Alt+Enter, and Alt+Right / Alt+Left on a row with no group or tree of its own open and close the band. The band is a region to assistive technology named "Details of" the row's first cell, and that cell says "Details open" or "Details closed" and whether the row is expanded when the row has no tree of its own; the framework has no relation from the row to the region yet. Bands are placed at render from the rows as they are, so a band stays under its row in the frame a row is added or deleted above it.
- **Pivot.** Row fields, column fields, value fields and filters; generated column groups; subtotals and grand totals; drill-through from a value to its source rows. The pivot reads the same snapshot as the flat view and never changes the rows.

## B15. Accessibility and languages

As built, the drawn element is a grid node of the accessibility tree with the row and column counts; while assistive technology is connected (or a host asks, `describe_for_assistive_technology`) it holds a row per row in view, the titles first, each holding its cells: titles as column headers with their sort, cells as grid cells with their row and column index, the title as name, the shown text as value, selected and read-only; a group row as a row with a row header that says whether it is open. The active cell is named the grid's active descendant, and the focused frame (`set_accessible_name`, "Table" by default) says it as its value.

Keyboard operation is complete without a pointer: every entry of the cell and column menu, which Shift+F10 or the Menu key opens under the active cell (the same menu a secondary click opens), is also an action with its own keys where it has one. The active cell's outline shows where the keyboard is, a group row's across its first cell. Right-to-left layout mirrors pinning and alignment. Number, date and currency formats follow the locale. Roles and keyboard start at M1; a full screen-reader pass is an M6 exit criterion.

## B16. Performance budgets

Budgets are for an Intel Mac, release build, one million rows unless stated. The "measured" column is single operations in isolation, not the full pipeline: the frame, the sort by one numeric key and the text sorts from the 1.0 baseline on an 8-core arm64 Linux machine ([`docs/perf-baseline.md`](../perf-baseline.md), which also gives them as ratios to a reference pass), the rest from the scratch benchmark on a 2-core 2.1 GHz Linux machine.

Over a table of 100,000 rows or more, every query and pivot runs off the window's thread, the old rows shown until the new ones are in: [`background.md`](background.md).

| Measure | Budget | Measured in isolation |
|---|---|---|
| Frame time while scrolling, about 2,500 visible cells | under 6 ms; 60 fps held | **Met on the Intel Mac for scrolling:** 5.4 to 5.8 ms at 2,496 cells on the default backend, 5.2 ms on the faster one, for the grid's share before the renderer and without the semantic shadow, which is not built. A scrollbar drag that shows a new screen every frame is 7.0 to 7.2 ms on the default backend. On the 8-core Linux machine, at 2,880 cells and 100,000 or 1,000,000 rows, 4.0 to 4.3 ms mean scrolling and 5.1 to 5.4 ms a screen a frame, 99th percentile 8.3 to 10.3 ms when new text comes in, so 60 fps is not held throughout. See `docs/status.md` |
| Open 1 million rows by 50 columns (memory) to first frame | under 100 ms after load | n/a |
| Sort by one numeric key | under 150 ms, off the main thread | 65 to 66 ms |
| Sort by two keys | under 200 ms | 68 ms |
| First sort of a text column by collation (250,000 distinct values) | under 1.5 s, with progress, old order kept | 489 to 499 ms, about 906,000 distinct values |
| Later sorts of the same text column | under 150 ms | 70 ms |
| Filter, numeric predicate | under 50 ms | 5.8 ms |
| Filter, text contains | under 150 ms | 16 to 69 ms |
| Group by one column with two aggregates | under 150 ms | 2.5 to 49 ms |
| Pivot with one row field and one column field | under 250 ms | 2.8 ms |
| Height index update or lookup | under 1 µs | 83 ns |
| Apply 10,000 live updates per second | no dropped frames | n/a |
| Windowed source, 100 million rows | scroll and jump stay exact (rule 7) | n/a |
| Memory, 1 million rows by 20 mixed columns | under 400 MB | n/a |

CI enforces deterministic counters (cells painted per frame, text shapes per frame, shadow elements per frame, pipeline stages re-run per change), not timings. Timings come from `cargo xtask perf` (scroll, sort and edit at 100,000 and 1,000,000 rows, as ratios to a reference pass measured in the same run), the `frames` example and the `bench` example, and go in `docs/status.md`. The baseline for 1.0, and where each budget stands against it, is [`docs/perf-baseline.md`](../perf-baseline.md).
