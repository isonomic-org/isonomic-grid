# Virtualization

Prefix `VIRT`. QA plan: [virtualization-qa.md](virtualization-qa.md). Specification: B7 (layout), B8 (rendering, scrolling), B16 (budgets), rule 9 (layout does arithmetic, not allocation; offsets are 64-bit).

## Summary

Virtualization is what lets a grid of a hundred million rows cost the same per frame as one of a hundred: only the cells inside the viewport are laid out and painted, and the scroll position is turned into "which rows, which columns, at what pixel" by arithmetic. Every other feature sits on it. Selection, editing and hit testing all ask the same model where a cell is.

## Expected behaviour

| ID | Behaviour |
|---|---|
| VIRT-B1 | A frame visits only the rows and columns that intersect the viewport, plus the pinned bands. Its cost does not grow with the row or column count. |
| VIRT-B2 | An axis of uniform size holds no per-item state: offset and index are a multiplication and a division (rule 9). |
| VIRT-B3 | An axis of variable sizes answers offset-to-index and index-to-offset in O(log n) from a prefix-sum tree, and a size change is O(log n). |
| VIRT-B4 | Offsets are 64-bit. The scroll position is (anchor item, pixels within it), so a position deep in a large table is exact, not a rounded float. |
| VIRT-B5 | The standard scrollbars work over a range scaled to what the toolkit can address; dragging the thumb reaches the first and the last row exactly. |
| VIRT-B6 | Pinned bands (start, end, top, bottom) do not scroll on their pinned axis and are laid out by the same model, giving up to nine regions. |
| VIRT-B7 | Hit testing is the inverse of layout over the same model: a point gives region, row, column and zone without touching any element. |
| VIRT-B8 | Reveal: asking for a cell scrolls the least distance that makes it fully visible, clear of the pinned bands. |
| VIRT-B9 | Wheel and trackpad scroll by pixels on both axes; the end of the content is a hard stop with no overshoot beyond the last row. |
| VIRT-B10 | Scroll anchoring: when rows are inserted, removed or resized above the viewport, the anchor row stays where it is on screen. |
| VIRT-B11 | Resizing the window or a column keeps the anchor and re-derives the visible ranges in the same frame. |
| VIRT-B12 | A frame shapes at most a budgeted number of new text lines; cells past the budget are empty for that frame and fill in on the next ones (B8). |
| VIRT-B13 | Automatic row heights (later): rows start from an estimate, are measured when first visible, and anchoring hides the settling. |
| VIRT-B14 | Rows a windowed source has not loaded paint a skeleton; the scrollbar works with an exact count, a growing lower bound or no count (B5). |
| VIRT-B15 | Deterministic counters (cells painted, lines shaped per frame) are exposed for tests; CI checks counters, not timings (B16). |

## Edge cases

| ID | Case | Expected |
|---|---|---|
| VIRT-E1 | Zero rows, zero columns, or both | An empty body; headers still drawn; no division by zero. |
| VIRT-E2 | Viewport of zero or negative size (window minimised) | Empty ranges; no panic. |
| VIRT-E3 | Content shorter than the viewport | No scroll; maximum scroll is zero; wheel does nothing. |
| VIRT-E4 | Pinned bands wider than the viewport | The scrolling band has zero width; pinned bands clip; hit testing still answers. |
| VIRT-E5 | Total height beyond what a 32-bit float pixel can address (about 16.7 million) | Exact: the anchor row is an integer and only the offset within the row is a float. |
| VIRT-E6 | Total height beyond the toolkit's scrollbar range | The scrollbar is scaled; one thumb pixel is many rows; wheel and keys still move by exact pixels and rows. |
| VIRT-E7 | Row count changes while scrolled to the end | The anchor is clamped; the last row stays at the bottom edge. |
| VIRT-E8 | The anchor row is deleted or filtered out | The anchor moves to the next surviving row, else the previous. |
| VIRT-E9 | A column of zero width, or hidden | Skipped by ranges and hit testing; never the target of reveal. |
| VIRT-E10 | Fractional scale factors (125 %, 150 %) | Cell edges snap to device pixels; no seams or doubled grid lines between bands. |
| VIRT-E11 | A fling that crosses a million rows in one frame | One frame's work; no intermediate rows are visited. |
| VIRT-E12 | Scrollbar drag showing a new screen every frame | Bounded by the shaping budget; frames stay short and the text catches up within a few frames after release. |
| VIRT-E13 | Sizes that are not finite, or negative | Clamped at the boundary into the axis; never stored. |
| VIRT-E14 | Reveal of a cell inside a pinned band | No scroll on the pinned axis. |
| VIRT-E15 | The active editor's cell scrolls out of view | The editor moves with the cell and is clipped; it is not destroyed and its text survives. |

## Accessibility

- The semantic shadow (B15) holds one row element per *visible* row with its one-based index, and the table's total row and column counts, so a screen reader knows where it is in a table it cannot see whole.
- Keyboard movement always reveals the active cell; focus never rests on a cell that is not drawn.
- Scrolling honours reduced motion: no animated scroll-to when it is set.
- The shadow is rebuilt from the same visible ranges as the paint, so it cannot drift from what is on screen.

## References

**AG Grid.** Row and cell elements are created and destroyed as the viewport moves.
- First and last row to render from the scroll position and a buffer: [`rendering/rowRenderer.ts` L1686](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/rendering/rowRenderer.ts#L1686) (`workOutFirstAndLastRowsToRender`); the row buffer option at [L1676](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/rendering/rowRenderer.ts#L1676); a cap of 500 rendered rows at [L1760](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/rendering/rowRenderer.ts#L1760).
- Reusing row controllers across a redraw: [`recycleRows` L1493](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/rendering/rowRenderer.ts#L1493). Rows kept though off-screen (focused, editing): [`doNotUnVirtualiseRow` L1848](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/rendering/rowRenderer.ts#L1848).
- Heights past the browser's largest element: the container is capped and an offset is derived from the scroll fraction: [`rendering/rowContainerHeightService.ts` L45](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/rendering/rowContainerHeightService.ts#L45) (`updateOffset`).
- Column windowing: [`columns/columnViewportService.ts` L105](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/columns/columnViewportService.ts#L105) (`extractViewportColumns`).
- Work spread over frames, ordered by scroll direction: [`misc/animationFrameService.ts` L86](https://github.com/ag-grid/ag-grid/blob/76d2dae3533e71871b5254e46b41d92e6437ec3f/packages/ag-grid-community/src/misc/animationFrameService.ts#L86) (`createTask`).
- Lessons: the stretch trick is the same idea as `ScrollScale` here; "do not un-virtualise the editing row" is VIRT-E15; frame-spread work is the shaping budget.

**TanStack Virtual** (TanStack Table has no virtualizer of its own).
- The whole engine is one file: [`virtual-core/src/index.ts` L487](https://github.com/TanStack/virtual/blob/35112b84bb857917925c47486ecc294a43f185aa/packages/virtual-core/src/index.ts#L487) (`Virtualizer`).
- Visible range by binary search over measured offsets: [`calculateRange` L2035](https://github.com/TanStack/virtual/blob/35112b84bb857917925c47486ecc294a43f185aa/packages/virtual-core/src/index.ts#L2035); overscan applied in [`defaultRangeExtractor` L103](https://github.com/TanStack/virtual/blob/35112b84bb857917925c47486ecc294a43f185aa/packages/virtual-core/src/index.ts#L103).
- Estimated sizes replaced by measured ones: [`resizeItem` L2261](https://github.com/TanStack/virtual/blob/35112b84bb857917925c47486ecc294a43f185aa/packages/virtual-core/src/index.ts#L2261), which also corrects the scroll offset when an item above the viewport changes size.
- Lesson: estimate, measure, adjust the offset is the recipe for VIRT-B13.

**Glide Data Grid.** One canvas; the closest reference to this engine's painter.
- The frame: [`render/data-grid-render.ts` L115](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/internal/data-grid/render/data-grid-render.ts#L115) (`drawGrid`).
- Walking only visible columns and rows: [`render/data-grid-render.walk.ts` L66](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/internal/data-grid/render/data-grid-render.walk.ts#L66) (`walkColumns`) and [L21](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/internal/data-grid/render/data-grid-render.walk.ts#L21) (`walkRowsInCol`).
- Scrolling by copying the last frame and drawing only the exposed strip: [`render/data-grid-render.blit.ts` L21](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/internal/data-grid/render/data-grid-render.blit.ts#L21) (`blitLastFrame`), allowed by [`computeCanBlit` L233](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/internal/data-grid/render/data-grid-render.blit.ts#L233).
- Effective columns with sticky ones first, and point to row: [`render/data-grid-lib.ts` L205](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/internal/data-grid/render/data-grid-lib.ts#L205) (`getEffectiveColumns`), [L264](https://github.com/glideapps/glide-data-grid/blob/0875d78cc41535a39f8b417ff88ce1ebe129c363/packages/core/src/internal/data-grid/render/data-grid-lib.ts#L264) (`getRowIndexForY`).
- Lesson: blitting has no equivalent in a retained scene; the kept shaped lines per cell play that part here.

**Handsontable.** Its own table renderer, with calculators per axis.
- Row calculator and its calculation types: [`walkontable/src/calculator/viewportRows.ts` L35](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/3rdparty/walkontable/src/calculator/viewportRows.ts#L35), [`calculationType/renderedRows.ts` L7](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/3rdparty/walkontable/src/calculator/calculationType/renderedRows.ts#L7) (rendered, as distinct from fully and partly visible).
- Turning virtualization off: [`viewport/viewport.ts` L274](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/3rdparty/walkontable/src/viewport/viewport.ts#L274) (`renderAllRows`).
- Scroll a cell into view with snapping: [`scroll/scroll.ts` L70](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/3rdparty/walkontable/src/scroll/scroll.ts#L70) (`scrollViewport`).
- Reusing elements in order: [`utils/orderView/view.ts` L18](https://github.com/handsontable/handsontable/blob/4be2f8d051d2645716e3276894126c94a73cf9c4/handsontable/src/3rdparty/walkontable/src/utils/orderView/view.ts#L18) (`OrderView`).
- Lesson: "fully visible" against "partly visible" ranges are both needed: reveal uses the first, paint the second.

**MUI X.** A separate virtualizer package.
- Render context from scroll position and buffers: [`x-virtualizer/src/features/virtualization/virtualization.ts` L902](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-virtualizer/src/features/virtualization/virtualization.ts#L902) (`computeRenderContext`); pixel buffers defaulting to 150 at [L210](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-virtualizer/src/features/virtualization/virtualization.ts#L210); the buffer grows in the scroll direction at [L286](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-virtualizer/src/features/virtualization/virtualization.ts#L286).
- Row positions built only when a height differs from the first: [`x-virtualizer/src/features/dimensions.ts` L106](https://github.com/mui/mui-x/blob/fb54caf396f4abbb20e1448d968fb4f244ed0b3b/packages/x-virtualizer/src/features/dimensions.ts#L106).
- Lesson: uniform heights carry no positions array there either: the same rule as rule 9.

**Perspective.** A virtual table asks the engine for exactly the visible window.
- Viewport from scroll position: [`regular-table/src/ts/scroll_panel.ts` L618](https://github.com/finos/regular-table/blob/cfdb5fbdb7027f48e42bf7cbbd324a2f52eac562/src/ts/scroll_panel.ts#L618) (`_calculate_viewport`); the panel height capped at the browser's maximum at [L738](https://github.com/finos/regular-table/blob/cfdb5fbdb7027f48e42bf7cbbd324a2f52eac562/src/ts/scroll_panel.ts#L738).
- The window fetched from the view: [`viewer-datagrid/src/ts/data_listener/index.ts` L67](https://github.com/perspective-dev/perspective/blob/27b269b77807184a9c597c618fa014dadb9184b2/packages/viewer-datagrid/src/ts/data_listener/index.ts#L67).
- Lesson: this is the windowed-source mode of B5: the view asks for a rectangle of rows and columns and nothing else.

**Rust and the same UI framework.**
- The framework's uniform list: visible range by division: [`gpui/src/elements/uniform_list.rs` L476](https://github.com/zed-industries/zed/blob/ce8287d2db6a529656c58b26161187b499652caf/crates/gpui/src/elements/uniform_list.rs#L476). Its variable list: a sum tree of measured and unmeasured items with an overdraw margin: [`gpui/src/elements/list.rs` L64](https://github.com/zed-industries/zed/blob/ce8287d2db6a529656c58b26161187b499652caf/crates/gpui/src/elements/list.rs#L64).
- The editor's table chooses between them: [`ui/src/components/data_table.rs` L420](https://github.com/zed-industries/zed/blob/ce8287d2db6a529656c58b26161187b499652caf/crates/ui/src/components/data_table.rs#L420) (`uniform_list`), [L448](https://github.com/zed-industries/zed/blob/ce8287d2db6a529656c58b26161187b499652caf/crates/ui/src/components/data_table.rs#L448) (`variable_row_height_list`).
- Component table: rows through the uniform list, and visible columns laid out by one element per row: [`component/src/table/state.rs` L182](https://github.com/longbridge/gpui-kit/blob/9c23699cebdf9222964a41dd12e9825ada246fde/crates/component/src/table/state.rs#L182) (`TableRowCells`), visible range reported at [L142](https://github.com/longbridge/gpui-kit/blob/9c23699cebdf9222964a41dd12e9825ada246fde/crates/component/src/table/state.rs#L142); its variable list: [`base/src/virtual_list.rs`](https://github.com/longbridge/gpui-kit/blob/9c23699cebdf9222964a41dd12e9825ada246fde/crates/base/src/virtual_list.rs).
- Immediate mode: skip to the first visible row by division and add blank space for the rest: [`egui_extras/src/table.rs` L1218](https://github.com/emilk/egui/blob/daf857d151953189a1c52cbd805d76ebce7da761/crates/egui_extras/src/table.rs#L1218) (`rows`); varying heights at [L1308](https://github.com/emilk/egui/blob/daf857d151953189a1c52cbd805d76ebce7da761/crates/egui_extras/src/table.rs#L1308).
- Large tables: 64-bit row numbers, a prefetch call with the visible range, and a delegate that answers row offsets: [`egui_table/src/table.rs` L173](https://github.com/rerun-io/egui_table/blob/865eac2a5a8750785923f45d3bda83e4183c9554/egui_table/src/table.rs#L173) (`PrefetchInfo`), [L220](https://github.com/rerun-io/egui_table/blob/865eac2a5a8750785923f45d3bda83e4183c9554/egui_table/src/table.rs#L220) (`row_top_offset`); sticky columns in [`split_scroll.rs` L27](https://github.com/rerun-io/egui_table/blob/865eac2a5a8750785923f45d3bda83e4183c9554/egui_table/src/split_scroll.rs#L27).
- Lesson: the element-per-cell tables stop scaling at a few thousand visible cells, which is why this engine paints one element (B8).

## Implementation strategy

**What exists.** `grid-layout` has `Axis` (uniform by arithmetic; variable with prefix sums), `GridLayout` with `visible_rows`, `visible_columns`, `hit`, `cell_rect`, `reveal` and `max_scroll`, three bands per axis, `ScrollAnchor` (index and offset within) and `ScrollScale` (64-bit content mapped onto the toolkit's range). `grid-gpui` paints one element, keeps shaped lines per cell and per text, shapes within a budget per frame, and implements the scrollbar interface. Tests count cells and shapes per frame.

**What is missing, in order.**

1. **Overscan as a number, not a behaviour.** Today a new row's text arrives over the frames after it appears. Add an overscan of rows and columns to the ranges *for shaping only*: lines for rows just outside the viewport are shaped with whatever budget a frame has left, in the direction of travel. Nothing extra is painted, so the painted-cell counter does not change.
2. **Anchor through data changes.** `ScrollAnchor` holds an index. Hold a row ID beside it, and after a change set re-find the index, falling to the next surviving row (VIRT-E8). This belongs in `grid-layout` as a pure function over (anchor, old order, new order) and is used by sort and filter too.
3. **Variable row heights.** The prefix-sum axis exists for columns. For rows it needs a sparse form: a default height and a tree over only the rows that differ, so an untouched table keeps the arithmetic path and rule 9 holds. Measure on first paint, write the size, correct the anchor in the same frame.
4. **Skeletons and inexact counts.** The row axis takes its count from `Count::{Exact, AtLeast, Unknown}`. For a lower bound, the axis grows as pages arrive and the anchor keeps the view still; for unknown, the scrollbar shows a thumb of fixed size and the end is found by reaching it.
5. **Device-pixel snapping.** Snap band and cell edges once in layout, not in each painter, so seams cannot open between bands (VIRT-E10).
6. **Counters as API.** The per-frame counters become a small public struct that tests and `cargo xtask report` read, so the budget in B16 is enforced in one place.

**What not to build.** Element recycling, blitting and row caps are answers to costs this engine does not have. Do not add an "all rows rendered" switch; a test that needs every row asks the model.

**Numbers to keep.** Any change here comes with `frames` timings on both backends (see `docs/status.md`) and unchanged counters: cells painted per frame equal the visible cells; shapes per frame at most the budget.

## Open questions

1. Should overscan shaping run when the pointer is idle (after scroll settles) to pre-shape a screen each way? Recommended: yes, bounded by the same budget.
2. Is the scaled scrollbar acceptable past about ten million rows, where one thumb pixel is thousands of rows, or does the grid need a "go to row" control? Recommended: both; the control is small.
3. With variable heights, is the total height exact or an estimate until every row is measured? Recommended: an estimate, as every reference does, with anchoring hiding the corrections.
