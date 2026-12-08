# Keys and pointer

"Command" below is Command on macOS and Control elsewhere.

## Moving and selecting

| Key | Does |
|---|---|
| Arrows | Move the active cell |
| Shift with arrows | Extend the selected range |
| Page Up, Page Down | Move a screen; with Shift, extend |
| Home, End | First or last column of the row; with Shift, extend |
| Command with Left or Right | The same as Home and End |
| Command with Up or Down | First or last row of the column; with Shift, extend |
| Command with Home or End | First or last cell of the grid |
| Tab, Shift with Tab | Next or previous cell, wrapping to the next or previous row |
| Shift with Space | Select the active cell's row |
| Control with Space | Select the active cell's column |
| Command with A | Select everything |

## Editing

| Key | Does |
|---|---|
| Any character | Start an edit that replaces the cell |
| Enter, F2, double click | Open the cell with its own text |
| Enter | Confirm and move down |
| Escape | Cancel the edit |
| Arrows, Home, End | In a cell opened with its own text, move the caret; in an edit begun by typing, confirm and move |
| Backspace, Delete | Remove before or after the caret; with no edit open, Backspace starts an empty edit and Delete clears the selection |
| Command with C, X, V | Copy, cut and paste tab-separated text |
| Command with Z, Shift with Command and Z | Undo and redo |

Text a column cannot hold is refused: the cell stays open, marked, until the text is fixed or the edit is cancelled. A paste with such a field changes nothing.
| Space, on a yes-or-no cell | Flip it: true becomes false; false or empty becomes true |

## Search

| Key | What it does |
|---|---|
| Command-F (Control-F off macOS) | Open the search bar |
| Typing in the bar | Show only the rows that hold the text in some text column, ignoring case and accents |
| Enter | Go to the rows found; the search stays, and the bar stays to show it |
| Escape, in the bar | Close the bar and show every row again |

## Find and filter

| Key | Does |
|---|---|
| Command with Shift and F | Open the find bar |
| Typing in the find bar | Count the cells that hold the text, ignoring case and accents; no row is hidden |
| Enter, F3 | Go to the next match, wrapping; F3 works with the bar closed too |
| Shift with Enter, Shift with F3 | Go to the previous match |
| Escape, in the find bar | Close it; the active cell stays on the match |
| Alt with Down | Open the active cell's column filter menu |
| Enter, in a filter menu or the builder | Apply it |
| Escape, in a filter menu or the builder | Close it and change nothing |

## Pointer

| Gesture | Does |
|---|---|
| Click | Make a cell active; with Shift extend the range to it; with Command start another range |
| Drag from a cell | Select a range; held past an edge, scroll that way |
| Double click a cell | Open it with its own text |
| Click a group row | Open or close the group |
| Click a column title | Sort by it: ascending, descending, then not at all |
| Drag a column title | Move the column |
| Drag a column's right edge | Resize it |
| Double click a column's right edge | Fit it to the text it shows |
| Wheel, scrollbars | Scroll |
| Secondary click on a column title or a cell | Open the menu: sort ascending or descending, clear the sort, filter the column, clear its filter, open the filter builder, clear all filters, pin the columns up to this one, unpin, fit the column, hide it, show hidden columns, cut, copy, paste. A cell outside the selection becomes the selection first |
| In a filter menu | Choose a condition, check or uncheck values (each with the rows it keeps), Select all, Clear, Apply. A press outside closes it |
| In the filter builder | Switch a group between All and Any, add a condition or a group, choose a condition's column and kind, remove parts, Apply |
| Clear filters, in the status bar | Clear every column condition and the built filter |

## Actions without a key

A host can bind these or put them in its own menus. They act on the column last opened with a secondary click, or else on the active cell's column: `SortAscending`, `SortDescending`, `ClearSort`, `PinThroughColumn`, `UnpinColumns`, `FitColumn`, `HideColumn`, `ShowAllColumns`, `ClearColumnFilter`, `ClearFilters`, `BuildFilter`.
