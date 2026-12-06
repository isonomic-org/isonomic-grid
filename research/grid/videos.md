# Capture list

For each feature: the public demo to open and exactly what to record. Nothing here has been recorded yet; this is the shot list. Every URL answered on 6 December 2026.

## How to capture

- One clip per row, 10 to 30 seconds, window 1280 by 800, pointer visible, key presses shown by an on-screen key display where the row is about keys.
- File name: `videos/<feature>/<id>.mp4`, with `<id>` from the table (`videos/sort/V-SORT-3.mp4`). Clips live beside this file when the directory moves to the research repository.
- Start each clip from a freshly loaded page so the state is known. Say in the clip's sidecar note (`<id>.md`, two lines) the date and anything that differed from the row.
- Record behaviour, not branding: crop to the grid.
- A clip is for comparing behaviour with this engine's. Pair each with the QA cases named in the last column once this engine has the feature.

Demo pages used throughout:

| Short name | URL |
|---|---|
| AG Grid demo | https://www.ag-grid.com/example/ |
| AG Grid docs | https://www.ag-grid.com/javascript-data-grid/ followed by the page named in the row |
| TanStack Table examples | https://tanstack.com/table/latest/docs/framework/react/examples/ followed by the example named |
| TanStack Virtual examples | https://tanstack.com/virtual/latest/docs/framework/react/examples/ followed by the example named |
| Glide demo | https://grid.glideapps.com/ |
| Glide stories | https://glideapps.github.io/glide-data-grid/ (pick the story named in the row from the sidebar) |
| Handsontable demo | https://handsontable.com/demo |
| Handsontable docs | https://handsontable.com/docs/javascript-data-grid/ followed by the page named |
| MUI X docs | https://mui.com/x/react-data-grid/ followed by the page named |
| MUI X demo | https://mui.com/x/react-data-grid/demo/ |
| Perspective | https://perspective-dev.github.io/ (the examples on the home page) |
| Regular Table | https://finos.github.io/regular-table/ |
| Component table | https://longbridge.github.io/gpui-component/docs/components/table (documentation; record the story app built from the repository) |
| Immediate-mode tables | https://www.egui.rs/#demo (Table demo window) and https://rerun-io.github.io/egui_table/ |

## 1. Typed columns

| ID | Demo | Record | Compare with |
|---|---|---|---|
| V-TYPE-1 | AG Grid docs, `cell-data-types/` | The first example: scroll across number, date, boolean and object columns; show alignment, the checkbox and the date format | TYPE-Q68, Q70 |
| V-TYPE-2 | AG Grid docs, `cell-data-types/` | Double click a number cell, type letters, press Enter; then a date cell, showing its editor | TYPE-Q72, Q73 |
| V-TYPE-3 | Handsontable docs, `cell-type/` | The cell types example: open the editor of a numeric, date, dropdown and checkbox cell in turn | TYPE-Q72 |
| V-TYPE-4 | Handsontable docs, `cell-validator/` | Type an invalid value into a validated column; show the invalid mark and that the value stays | TYPE-Q73 (this engine refuses instead) |
| V-TYPE-5 | MUI X docs, `column-definition/` | The column types example: sort and edit a number, date, single-select and boolean column | TYPE-Q42, Q72 |
| V-TYPE-6 | Glide demo | Scroll across the cell kinds (text, number, image, bubbles, boolean, link); open the overlay editor on three kinds | TYPE-Q70, Q71 |
| V-TYPE-7 | Perspective | In a datagrid example open a column's settings and change its number and date format | TYPE-Q63 |

## 2. Virtualization

| ID | Demo | Record | Compare with |
|---|---|---|---|
| V-VIRT-1 | AG Grid demo | Set the row count to the largest option; wheel-scroll slowly, then fling; watch for blank rows filling in | VIRT-Q52, Q71 |
| V-VIRT-2 | AG Grid demo | Drag the vertical thumb top to bottom and back; then scroll horizontally across all columns | VIRT-Q58, Q23 |
| V-VIRT-3 | AG Grid docs, `massive-row-count/` | Scroll to the end of the example and read the last row number | VIRT-Q37, Q47 |
| V-VIRT-4 | AG Grid docs, `dom-virtualisation/` | With the browser's element inspector open beside the grid, scroll and show rows being added and removed | VIRT-Q50 |
| V-VIRT-5 | TanStack Table examples, `virtualized-rows` | Scroll 50,000 rows; then sort a column while scrolled to the middle | VIRT-Q51, SORT-Q61 |
| V-VIRT-6 | TanStack Table examples, `virtualized-columns` | Scroll horizontally across all columns at speed | VIRT-Q23 |
| V-VIRT-7 | TanStack Virtual examples, `dynamic` | Rows of varying height: jump to the middle and watch the content settle | VIRT-Q69 |
| V-VIRT-8 | Glide demo | The one-million-row example: fling, then drag the thumb; watch text never blank | VIRT-Q52, Q64 |
| V-VIRT-9 | Regular Table, the two-billion-rows example | Drag the thumb to the end; read the last row; scroll by one wheel notch | VIRT-Q40, Q47 |
| V-VIRT-10 | Handsontable docs, `row-virtualization/` | Scroll the example; resize the browser window while scrolled | VIRT-Q61 |
| V-VIRT-11 | MUI X docs, `virtualization/` | The 100,000-row example: scroll both axes; note the buffer in the scroll direction | VIRT-Q57 |
| V-VIRT-12 | Immediate-mode tables, `egui_table` demo | Set the row count high; scroll with sticky columns on; scroll to a row by number | VIRT-Q65, Q37 |

## 3. Sort

| ID | Demo | Record | Compare with |
|---|---|---|---|
| V-SORT-1 | AG Grid docs, `row-sorting/` | Click one header three times: ascending, descending, none; watch the arrow | SORT-Q52, Q53 |
| V-SORT-2 | AG Grid docs, `row-sorting/` | Shift-click a second and third header; show the priority numbers; then plain-click one | SORT-Q55, Q56 |
| V-SORT-3 | AG Grid docs, `row-sorting/` | In an example with empty cells, sort ascending then descending and show where the empty cells go | SORT-Q5 (this engine keeps nulls last both ways) |
| V-SORT-4 | TanStack Table examples, `sorting` | Click through the cycle on a text and a number column; note that numbers start descending | SORT-Q52, open question 1 |
| V-SORT-5 | Handsontable docs, `rows-sorting/` | Sort a column holding empty cells both ways; then the multi-column example with a modifier click | SORT-Q5, Q55 |
| V-SORT-6 | MUI X docs, `sorting/` | Single sort cycle; then the multi-sort example with a modifier | SORT-Q52, Q55 |
| V-SORT-7 | Perspective | In a datagrid, click a header, then Shift-click it to sort by absolute value; add a second sort from the settings panel | SORT-Q55 |
| V-SORT-8 | AG Grid demo | Select a few rows, then sort, and show the selection following its rows | SORT-Q60 |
| V-SORT-9 | Component table story app | Click a sortable header through its cycle; Shift-click another | SORT-Q52, Q55 |

## 4. Filter

| ID | Demo | Record | Compare with |
|---|---|---|---|
| V-FILT-1 | AG Grid docs, `filtering-overview/` | Open a text column's filter, choose "contains", type; add a second condition with OR | FILT-Q78, Q79 |
| V-FILT-2 | AG Grid docs, `filtering-overview/` | A number column: "in range" with two bounds; then "blank" | FILT-Q80, Q22 |
| V-FILT-3 | AG Grid docs, `filter-set/` | Untick values in the checklist; use its search box and "select all"; then open another column's list and show it shrank | FILT-Q81, Q82, Q54 |
| V-FILT-4 | AG Grid docs, `filter-quick/` | Type two words in the quick filter; show each word matching a different column | FILT-Q45 |
| V-FILT-5 | AG Grid docs, `filter-advanced/` | Build a nested AND and OR expression in the builder | FILT-Q36, Q39 |
| V-FILT-6 | TanStack Table examples, `filters-faceted` | Type in a text filter with its suggestion list; drag a number range; show the counts | FILT-Q53, Q57 |
| V-FILT-7 | Handsontable docs, `column-filter/` | Open the dropdown menu: filter by condition, then by value; clear | FILT-Q78, Q81 |
| V-FILT-8 | MUI X docs, `filtering/` | The filter panel: pick column, operator, value; leave the value empty and show nothing is hidden | FILT-Q79 |
| V-FILT-9 | MUI X docs, `filtering/quick-filter/` | Quick filter with several words; with accents if the example has them | FILT-Q45, Q47 |
| V-FILT-10 | Glide stories, "Built in search" | Open search, type, step through results with next and previous; rows are highlighted, not hidden | FILT-Q85 |
| V-FILT-11 | Perspective | Add a filter from the settings panel, pick a value from the dropdown, switch the operator | FILT-Q65 |
| V-FILT-12 | AG Grid demo | Filter to zero rows; show the empty overlay; clear | FILT-Q77 |

## 5. Selection

| ID | Demo | Record | Compare with |
|---|---|---|---|
| V-SEL-1 | AG Grid docs, `cell-selection/` | Click, Shift-click, then drag a range; Control-click to add a second range | SEL-Q54 to Q56 |
| V-SEL-2 | AG Grid docs, `cell-selection/` | Shift-arrow to grow and shrink a range past its anchor; drag past the bottom edge and hold | SEL-Q15, Q16, Q57 |
| V-SEL-3 | AG Grid docs, `row-selection/` | Tick rows; Shift-click a run; the header box in its three states | SEL-Q68, Q69 |
| V-SEL-4 | AG Grid docs, `cell-selection/` | Select a range, then sort a column: show what the range covers afterwards | SEL-Q31, open question 1 |
| V-SEL-5 | Glide demo | Click a row marker, a column header and a cell range in turn; show how each clears or keeps the others | SEL-Q24, Q25 |
| V-SEL-6 | Glide demo | Drag-select past the right and bottom edges; watch the scroll speed | SEL-Q57, Q58, Q90 |
| V-SEL-7 | Handsontable docs, `selection/` | Several ranges with the modifier; overlapping ranges and how they shade; select all from the corner | SEL-Q80, Q26 |
| V-SEL-8 | MUI X docs, `row-selection/` | Checkbox selection; select all; then filter and show what stays selected | SEL-Q70 |
| V-SEL-9 | MUI X docs, `cell-selection/` | Drag a range; Shift-arrow; copy and show the clipboard text | SEL-Q56, Q84 |
| V-SEL-10 | TanStack Table examples, `row-selection` | Tick rows across pages; the "select all" box against "select page" | SEL-Q48 |
| V-SEL-11 | Component table story app | Row, column and cell selection modes with arrow keys | SEL-Q13 |

## 6. Editing

| ID | Demo | Record | Compare with |
|---|---|---|---|
| V-EDIT-1 | AG Grid docs, `cell-editing/` | Start by typing; by Enter; by F2; by double click. Show what the arrow keys do in each | EDIT-Q46 to Q50 |
| V-EDIT-2 | AG Grid docs, `cell-editing/` | Commit with Enter and with Tab; cancel with Escape; click away | EDIT-Q51 to Q55 |
| V-EDIT-3 | AG Grid docs, `cell-editors/` | Open the select, date and number editors; type an invalid number | EDIT-Q62, TYPE-Q72 |
| V-EDIT-4 | AG Grid docs, `undo-redo-edits/` | Three edits, undo three times, redo; then a paste and one undo | EDIT-Q85, Q80 |
| V-EDIT-5 | AG Grid docs, `cell-selection-fill-handle/` | Drag the handle from a two-number series; from a single value; upward to shrink | EDIT-Q88, Q39, Q40 |
| V-EDIT-6 | Glide demo | Type to start; Enter to open the overlay; Escape; Delete over a range; paste a block from a spreadsheet | EDIT-Q46, Q77, Q96 |
| V-EDIT-7 | Glide stories, "Add data" | Type in the trailing row to append a row | EDIT-Q54 |
| V-EDIT-8 | Handsontable demo | Type to start then press an arrow (commits and moves); F2 then an arrow (moves the caret) | EDIT-Q48, Q50 |
| V-EDIT-9 | Handsontable docs, `autofill-values/` | Fill down and right from a selection | EDIT-Q88 |
| V-EDIT-10 | Handsontable docs, `undo-redo/` | Edit, delete a row, undo both | EDIT-Q13, Q85 |
| V-EDIT-11 | MUI X docs, `editing/` | The validation example: type an invalid value and try to leave the cell; the server-side validation example with its delay | EDIT-Q58, Q60, Q89, Q90 |
| V-EDIT-12 | MUI X docs, `clipboard/` | Paste a block over several cells and rows | EDIT-Q80 |
| V-EDIT-13 | Perspective | Turn on editing in a datagrid; edit a cell; watch a second view of the same table update | EDIT-Q89 |

## 7 to 15. Later sweeps

One or two captures each, so the later feature files start with something to look at.

| ID | Area | Demo | Record |
|---|---|---|---|
| V-GRP-1 | Group | AG Grid demo | Drag a column to the group bar; open and close groups; read the aggregates |
| V-PIV-1 | Pivot | Perspective | Add a group-by and a split-by; open a row group; change the aggregate |
| V-KEY-1 | Keyboard | AG Grid docs, `keyboard-navigation/` | Arrows, Page keys, Home and End, Control with arrows, Tab across the row end |
| V-KEY-2 | Keyboard | Handsontable docs, `keyboard-shortcuts/` | The same keys, to compare the edge cases |
| V-COL-1 | Resize and reorder | TanStack Table examples, `column-sizing` | Drag an edge; double click it; both resize modes |
| V-COL-2 | Resize and reorder | AG Grid demo | Drag a header to reorder; drag it out to hide |
| V-PIN-1 | Pinning | AG Grid docs, `column-pinning/` | Pin left and right from the menu; scroll; drag a column into the pinned area |
| V-CLIP-1 | Clipboard | MUI X docs, `clipboard/` | Copy a range; paste into a text editor to show the format |
| V-EXP-1 | Export | AG Grid demo | Export to CSV from the context menu; open the file |
| V-A11Y-1 | Accessibility | AG Grid docs, `accessibility/` | With a screen reader on: move by cell, sort, and hear the announcements |
| V-THEME-1 | Theming | MUI X demo | Switch light and dark and the density setting |
| V-THEME-2 | Theming | AG Grid demo | Switch themes from the toolbar |
