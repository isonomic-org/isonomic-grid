# Selection

Prefix `SEL`. QA plan: [selection-qa.md](selection-qa.md). Specification: B9 (selection, keyboard, bulk actions), B11 (view state), B15 (accessibility), rule 2 (row IDs are stable; selection is held by ID).

## Summary

Selection is the grid's notion of "these cells": one active cell, any number of rectangular ranges, whole rows, whole columns, or everything. Copy, cut, paste, clear, fill, the status bar and the context menu all act on it. It is held by row ID and column ID, never by position, so it survives sorting, filtering, edits and reordering, and on a windowed source it never needs rows that are not loaded.

## Expected behaviour

| ID | Behaviour |
|---|---|
| SEL-B1 | There is one active cell. A click makes a cell active and selects it alone. |
| SEL-B2 | Shift-click extends the last range from its anchor to the clicked cell. The active cell stays at the anchor. |
| SEL-B3 | Command-click (Control off macOS) starts another range at the clicked cell, which becomes active; earlier ranges stay. |
| SEL-B4 | A drag from a cell selects the rectangle from the pressed cell to the cell under the pointer. Held past an edge, the grid scrolls that way and the range grows. |
| SEL-B5 | Arrow keys move the active cell and collapse the selection to it. With Shift they move the far corner of the last range. |
| SEL-B6 | Page Up, Page Down, Home, End, and Command with arrows or Home and End move by a screen, to the row's ends, to the data's edges and to the grid's corners; with Shift they extend. Tab and Shift-Tab move to the next and previous cell, wrapping across rows. |
| SEL-B7 | Shift-Space selects the active cell's row; Control-Space its column; Command-A everything. The active cell does not move. |
| SEL-B8 | The selection is stored as IDs: the active cell and each range's two corners by (row ID, column ID). After a sort, filter, edit or column move, the selection is put back on those IDs. |
| SEL-B9 | "Everything" is stored as a flag, not a rectangle, so rows that arrive later are selected too. |
| SEL-B10 | A row selection set (for a checkbox column and bulk actions) is `Only(ids)` or `AllExcept(ids)`. Select-all on a windowed source is `AllExcept({})`; unticking a row adds it to the exceptions. No row is enumerated to select all. |
| SEL-B11 | A checkbox column is optional: a box per row, a box in the header with three states (none, some, all), Shift-click for a run of rows. |
| SEL-B12 | Selected cells are painted with a wash; each range has a border; the active cell has a stronger border. Overlapping ranges do not darken twice. |
| SEL-B13 | A secondary click on a cell outside the selection selects that cell first, then opens the menu; inside the selection, it keeps the selection. |
| SEL-B14 | Row and column headers select: a click on a row header selects the row; on a column header it sorts (selection of a column is from the keyboard or the menu). |
| SEL-B15 | Actions on the selection (copy, clear, paste, fill) visit ranges in order and each cell once, even where ranges overlap. |
| SEL-B16 | The status bar shows count, sum, average, minimum and maximum of the selected cells. |
| SEL-B17 | Selection can be saved in the view state and restored (B11). |
| SEL-B18 | Escape with several ranges collapses to the active cell. A click on empty space below the rows does not change the selection. |

## Edge cases

| ID | Case | Expected |
|---|---|---|
| SEL-E1 | A range after a sort | Stored by its two corner IDs, so it becomes the rectangle between where those two rows now are. The rows inside may differ from before. See open question 1. |
| SEL-E2 | A corner's row is deleted or filtered out | The corner falls back to its last position, clamped to the view; when the row returns (filter cleared) the range is restored on it. |
| SEL-E3 | The active cell's row is deleted | The active cell goes to the row now at that position, else the last row. |
| SEL-E4 | The active cell's column is hidden | The active cell moves to the nearest shown column in the same row. |
| SEL-E5 | An empty grid (no rows or no columns) | No active cell; every key is a no-op; no panic. |
| SEL-E6 | Group rows inside a range | A group row has no row ID; it is covered by position. Copy skips it or writes its label: pin one. |
| SEL-E7 | A range across pinned and scrolling bands | One range; its border is drawn in pieces, one per band, with no seam and no doubled edge. |
| SEL-E8 | Shift-click with no range yet | Acts as a plain click. |
| SEL-E9 | Shift-arrow at the grid's edge | Stays; no wrap. |
| SEL-E10 | Tab on the last cell; Shift-Tab on the first | Stays (or leaves the grid for the next focusable element: decide for accessibility). |
| SEL-E11 | Command-click on a cell already inside a range | Adds a one-cell range today. Some grids deselect that cell instead. See open question 2. |
| SEL-E12 | Select all, then rows are inserted | They are selected (the flag). |
| SEL-E13 | Select all, then Shift-arrow | The selection becomes a real range from the active cell; the flag is cleared. |
| SEL-E14 | A drag that starts on a header edge, a group toggle or the scrollbar | Does not select. |
| SEL-E15 | Dragging while the data changes under the pointer | The anchor is held by ID; the far corner follows the pointer. |
| SEL-E16 | A range of 100 million by 50 cells | Stored as two corners; nothing is allocated per cell; painting touches only visible cells. |
| SEL-E17 | Thousands of ranges | A limit on the number of ranges with a clear refusal; containment tests stay fast for visible cells. |
| SEL-E18 | Releasing a drag outside the window | The drag ends where the pointer left; no stuck drag. |
| SEL-E19 | Focus leaves the grid | The selection stays but is drawn muted; the active cell's border is drawn without the focus ring. |

## Accessibility

- The active cell is the focus. The semantic shadow has cell elements for the active row; moving the active cell moves them (B15).
- Rows carry a selected state; the table says it allows multiple selection.
- Extending a selection announces its size ("3 rows by 2 columns selected"), not each cell.
- Selection is shown by a border as well as a wash, and both meet contrast in each theme.
- Everything a pointer can select can be selected from the keyboard, including several ranges (a key to start another range at the active cell is needed: see open question 3).

## References

**AG Grid.** Row selection is in the community package; cell ranges are enterprise.
- Selected rows held in a map by row ID: [`selection/selectionService.ts` L30](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/selection/selectionService.ts#L30); click and key handling: [L81](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/selection/selectionService.ts#L81) (`handleSelectionEvent`), [L125](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/selection/selectionService.ts#L125) (`setNodesSelected`).
- Shift-click runs of rows, with a root and an end, and what to deselect when the run shrinks: [`selection/rowRangeSelectionContext.ts` L22](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/selection/rowRangeSelectionContext.ts#L22) (`extend` at L159, `truncate` at L130).
- Header checkbox with three states: [`selection/selectAllFeature.ts`](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/selection/selectAllFeature.ts).
- Cell ranges: [`rangeSelection/rangeService.ts` L577](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-enterprise/src/rangeSelection/rangeService.ts#L577) (`setRangeToCell`), [L737](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-enterprise/src/rangeSelection/rangeService.ts#L737) (`extendLatestRangeToCell`), [L810](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-enterprise/src/rangeSelection/rangeService.ts#L810) (`extendLatestRangeInDirection`), drag at [L189](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-enterprise/src/rangeSelection/rangeService.ts#L189) and [L263](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-enterprise/src/rangeSelection/rangeService.ts#L263), and removing a clicked cell from the last range at [L1213](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-enterprise/src/rangeSelection/rangeService.ts#L1213) (`intersectLastRange`).
- Lessons: a range there holds row positions (it is dropped when grouping or pivoting changes, and after a sort it covers whatever rows are now at those positions); holding IDs (rule 2) is what lets this engine keep it on its rows.

**TanStack Table.**
- Row selection is a map from row ID to a flag: [`row-selection/rowSelectionFeature.utils.ts` L534](https://github.com/TanStack/table/blob/6d48b56fa6391526b9e38214e13b46e90d5e9501/packages/table-core/src/features/row-selection/rowSelectionFeature.utils.ts#L534) (`row_toggleSelected`), [L104](https://github.com/TanStack/table/blob/6d48b56fa6391526b9e38214e13b46e90d5e9501/packages/table-core/src/features/row-selection/rowSelectionFeature.utils.ts#L104) (`table_toggleAllRowsSelected`), sub-rows at [L965](https://github.com/TanStack/table/blob/6d48b56fa6391526b9e38214e13b46e90d5e9501/packages/table-core/src/features/row-selection/rowSelectionFeature.utils.ts#L965).
- Cell selection as bounds with add, subtract and merge: [`cell-selection/cellSelectionFeature.utils.ts` L776](https://github.com/TanStack/table/blob/6d48b56fa6391526b9e38214e13b46e90d5e9501/packages/table-core/src/features/cell-selection/cellSelectionFeature.utils.ts#L776) (`table_selectCellRange`), [L1044](https://github.com/TanStack/table/blob/6d48b56fa6391526b9e38214e13b46e90d5e9501/packages/table-core/src/features/cell-selection/cellSelectionFeature.utils.ts#L1044) (`table_extendCellSelection`), geometry at [`cellSelectionGeometry.ts` L36](https://github.com/TanStack/table/blob/6d48b56fa6391526b9e38214e13b46e90d5e9501/packages/table-core/src/features/cell-selection/cellSelectionGeometry.ts#L36) (`subtractCellSelectionBounds`).
- Lessons: selection by ID in a plain map is the headless shape; subtracting bounds is how "deselect inside a range" is done if open question 2 goes that way.

**Glide Data Grid.**
- The model: a current cell with its range and extra ranges, plus compact sets of rows and columns: [`internal/data-grid/data-grid-types.ts` L17](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/internal/data-grid/data-grid-types.ts#L17) (`GridSelection`), [L590](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/internal/data-grid/data-grid-types.ts#L590) (`CompactSelection`: sorted slices, not one entry per row).
- Selection modes and how row, column and range selection blend or exclude each other: [`internal/data-grid/use-selection-behavior.ts` L16](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/internal/data-grid/use-selection-behavior.ts#L16).
- Key bindings as a table of names: [`data-editor/data-editor-keybindings.ts` L76](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/data-editor/data-editor-keybindings.ts#L76).
- Scrolling while dragging past an edge: [`data-editor/use-autoscroll.ts`](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/data-editor/use-autoscroll.ts).
- Lessons: a compact set of slices is the right shape for "rows 5 to 2,000,000 selected"; blending rules need to be explicit, not emergent.

**Handsontable.**
- The selection controller: [`selection/selection.ts` L685](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/selection/selection.ts#L685) (`setRangeStart`), [L758](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/selection/selection.ts#L758) (`setRangeEnd`), keyboard moves at [L1167](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/selection/selection.ts#L1167) (`transformStart`) and [L1185](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/selection/selection.ts#L1185) (`transformEnd`), and whole rows, columns and all at [L3030](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/selection/selection.ts#L3030), [L2955](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/selection/selection.ts#L2955), [L2816](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/selection/selection.ts#L2816).
- Several ranges as layers: [`selection/range.ts` L11](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/selection/range.ts#L11); how they are drawn: [`selection/highlight/highlight.ts`](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/selection/highlight/highlight.ts).
- Lessons: "start" against "end" transforms are the same split as moving the active cell against extending; layered ranges darken where they overlap, which SEL-B12 avoids.

**MUI X.**
- Row selection with an include or exclude model: [`rowSelection/useGridRowSelection.ts` L57](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/hooks/features/rowSelection/useGridRowSelection.ts#L57), [L242](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/hooks/features/rowSelection/useGridRowSelection.ts#L242) (`selectRow`), [L493](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/hooks/features/rowSelection/useGridRowSelection.ts#L493) (`selectRowRange`), dropping selected rows that no longer exist at [L550](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid/src/hooks/features/rowSelection/useGridRowSelection.ts#L550).
- Cell selection (premium), with auto-scroll near the edges: [`cellSelection/useGridCellSelection.ts` L268](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid-premium/src/hooks/features/cellSelection/useGridCellSelection.ts#L268) (`selectCellRange`), [L384](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid-premium/src/hooks/features/cellSelection/useGridCellSelection.ts#L384), auto-scroll at [L423](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-data-grid-premium/src/hooks/features/cellSelection/useGridCellSelection.ts#L423).
- Lessons: the exclude model is `AllExcept` here; whether to drop selected IDs that vanish is a real choice (SEL-E2 keeps them).

**Perspective.** Mouse selection of areas in the grid plugin, kept as a list of rectangles: [`event_handlers/select_region.ts` L36](https://github.com/perspective-dev/perspective/blob/27b269b77807184a9c597c618fa014dadb9184b2/packages/viewer-datagrid/src/ts/event_handlers/select_region.ts#L36). Lesson: positions only; selection does not survive a new view.

**Rust and the same UI framework.**
- Component table: one selected row, column or cell at a time: [`component/src/table/state.rs` L77](https://github.com/longbridge/gpui-kit/blob/9c23699cebdf9222964a41dd12e9825ada246fde/crates/component/src/table/state.rs#L77) (`TableSelection`), [L931](https://github.com/longbridge/gpui-kit/blob/9c23699cebdf9222964a41dd12e9825ada246fde/crates/component/src/table/state.rs#L931) (`set_selected_cell`), moves at [L1348](https://github.com/longbridge/gpui-kit/blob/9c23699cebdf9222964a41dd12e9825ada246fde/crates/component/src/table/state.rs#L1348).
- Immediate mode: the caller holds the selection and marks rows: [`egui_extras/src/table.rs` L1517](https://github.com/emilk/egui/blob/daf857d151953189a1c52cbd805d76ebce7da761/crates/egui_extras/src/table.rs#L1517) (`set_selected`).
- Lesson: no native table has ranges; this engine's model is already ahead of them.

## Implementation strategy

**What exists.** `grid-interact` has `Selection { active, ranges }` in positions, with `click(cell, extend, add)`, `drag_to`, `select_all`, `select_row`, `select_column` and `navigate` for every move, and `RowSelection::{Only, AllExcept}` by row ID. `grid-gpui` holds the selection by ID in `held.rs`: after every selection change it notes the row and column IDs under the active cell and each range's corners, and after every change to rows or columns it puts the selection back; "all" is a flag. Pointer drag with edge scrolling, the keys in `docs/keys.md`, the context-menu rule and painting are in and tested.

**What is missing, in order.**

1. **Move the by-ID holder into `grid-interact`.** It is pure logic over (selection, old order, new order) and belongs with the headless model so it has headless tests; the view keeps a thin call. This is also where SEL-E2 to SEL-E4 are decided once.
2. **Checkbox column and row headers** (SEL-B11, B14): a leading band that paints boxes from `RowSelection`, the three-state header box, and Shift-click runs using the view's row order between two IDs.
3. **Row selection on a windowed source** (SEL-B10): already the right data shape; add `count(matched)` to the status bar and make copy and export stream `AllExcept` from the source.
4. **Status bar summaries** (SEL-B16): one pass over the selected ranges through the aggregate functions that exist, each cell once (SEL-B15); for "all" on a windowed source, ask the source.
5. **Range normalisation**: a function that turns overlapping ranges into disjoint rectangles for actions and for painting without double washes (SEL-B12, B15), and a cap on range count (SEL-E17).
6. **Keyboard for several ranges** and announcements, with the semantic shadow.
7. **Saved selection** in the view state (SEL-B17): serialize the held form (IDs), not positions.

**Costs to watch.** Painting asks "is this cell selected" for each visible cell: with r ranges that is r tests per cell. Keep the visible ranges clipped to the viewport per frame, so the cost is bounded by what is on screen, not by the selection's size.

## Open questions

1. **A range after a sort.** Keep the corners (today), keep the set of rows (a range becomes many), or collapse to the active cell? Recommended: keep the corners. It is cheap, matches the specification, and a spreadsheet user expects a rectangle; say plainly in the docs that the rows inside can change.
2. **Command-click inside a range.** Add a range (today) or deselect the cell? Recommended: keep adding; deselecting needs range subtraction and surprises as often as it helps.
3. **Starting another range from the keyboard.** Recommended: Shift-F8 toggles "add to selection" mode, as spreadsheets do.
4. **Do group rows belong to a copied range?** Recommended: skip them; a copied block should be rectangular data.
