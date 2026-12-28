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
| Command with Shift and Space | Tick or untick the active row's box in the column of row boxes (selects the row as a row, whether or not the column is shown) |
| Command with A | Select everything |
| Alt with Right, Alt with Left | Open or close the active row: a group, a tree row with rows under it, or else its detail band |
| Alt with Shift and Right or Left | Open or close the innermost collapsible column group holding the active column (`ExpandColumnGroup`, `CollapseColumnGroup`) |
| Alt with Enter | Open or close the active row's detail band, in a tree too; not while a cell is being edited |
| Command with Alt and Enter, Command-click | Open the active link cell's link, or the one pressed, through the host (only `http`, `https` and `mailto`; a plain click only selects) |

## Editing

| Key | Does |
|---|---|
| Any character | Start an edit that replaces the cell |
| Enter, F2, double click | Open the cell with its own text |
| Enter | Confirm and move down |
| Escape | Cancel the edit; while a row handle or the fill handle is held, let go of it and change nothing |
| Arrows, Home, End | In a cell opened with its own text, move the caret; in an edit begun by typing, confirm and move |
| Backspace, Delete | Remove before or after the caret; with no edit open, Backspace starts an empty edit and Delete clears the selection |
| Command with C, X, V | Copy, cut and paste tab-separated text |
| Command with Z, Shift with Command and Z | Undo and redo |
| Space, on a yes-or-no cell | Flip it: true becomes false; false or empty becomes true |

Text a column cannot hold is refused: the cell stays open, marked, with the reason written under it, until the text is fixed or the edit is cancelled. A paste with such a field changes nothing.

## Choice and date editors

A cell of a choice column, or of a column of several choices, lists the column's choices under it as it is edited: those whose label is the typed text first, then those that start with it, then those that hold it, ignoring case and accents. In a column of several choices the list matches the text after the last `;` and leaves out the choices already named. A date or date-time cell shows its month under it, with the day it names marked, or the host's day when it names none.

| Key | Does |
|---|---|
| Up, Down, in a choice editor | Move through the list; Down at the bottom stays on the last choice, and Up from the top, with nothing typed, leaves no choice marked |
| Enter, Tab, in a choice editor | Commit the marked choice, or, with something typed, the best match; in a column of several it takes the place of the text after the last `;` |
| Up, Down, in a date editor | A day earlier or later; a date-time keeps its time of day. From text that names no day, such as an empty cell's, today |
| Page Up, Page Down, in a date editor | A month earlier or later, the day cut to the end of a shorter month. From text that names no day, a month from today |
| Enter, Tab, in a date editor | Commit the date |

## Rows and fills

| Key | Does |
|---|---|
| Command with Enter | Add an empty row below the active row and go to it |
| Command with Shift and Enter | Add an empty row above the active row |
| Command with Backspace | Delete the rows the selection touches; more than `GridState::delete_confirm_rows` (one unless set) asks first in a dialog |
| Alt with Shift and Down or Up | Make the active row, or every row selected with it, half a rem taller or shorter, no shorter than the density's height; says how tall (`TallerRow`, `ShorterRow`) |
| Command with Alt and Up or Down | Move the selected rows up or down one row; refused while the view is sorted or grouped, on a read-only table, and next to a row of a paged source not loaded yet |
| Command with D | Fill down: copy the selection's top row into the rest, or, with one row selected, copy the row above |
| Command with R | Fill right: the same from the first column, or the column before |

Each is one step of undo, and undo puts deleted and moved rows back where they were. A value a column's rules refuse (it may not be empty, it must be at least or at most a value, it takes so many characters) refuses the edit, paste, fill or clear with the rule's reason; in the editor the cell stays open with it. A cell the host made read-only takes no edit, a clear passes over it, and its row is not deleted.

When a cell being edited changes elsewhere, the editor keeps what was typed. The first Enter shows the value that arrived; Enter again keeps the typed value, Escape keeps the one that arrived.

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
| Command with Alt and R | Show or hide the filter row under the titles |
| Alt with F | Go to the active column's field in the filter row; Tab, Shift+Tab and Escape there |
| Enter, in a filter menu or the builder | Apply it |
| Escape, in a filter menu or the builder | Close it and change nothing |

## Column panel

| Key | Does |
|---|---|
| Command with Alt and C | Open or close the column panel beside the cells |
| Command with Alt and F | Open or close the panel's filter tab |
| Up, Down | In the panel's list, move to the previous or next column |
| Alt with Up or Down | Move the list's column one place among the shown ones |
| Space, Enter | Show or hide the list's column |
| Escape | Close the panel and go back to the cells |

## Pointer

| Gesture | Does |
|---|---|
| Click | Make a cell active; with Shift extend the range to it; with Command start another range |
| Drag from a cell | Select a range; held past an edge, scroll that way |
| Double click a cell | Open it with its own text |
| Click a row's arrow | Open or close the group, tree row or detail band it belongs to; a detail band's arrow is the first thing in the row's first cell, hollow (▹ ▿) in a tree or pivot, so it is told apart from the tree's own |
| Click a yes-or-no cell's box | Flip it, as Space does; with Shift or Command the click only selects |
| Click a row's box in the column of row boxes | Tick or untick the row; with Shift, give every row from the one last ticked or unticked that row's state |
| Click the box in the header of that column | Select every row the view matches, or clear them all when all are selected |
| Click a choice or a day under an editor | Commit it; the arrows by the month's name go a month back or on |
| Drag the square on the selection's corner | Fill: down, up, left or right to the cell let go over, each column or row continuing its own series. The cells it would reach are outlined while it is held; one step of undo. Hidden while a cell is edited |
| Drag the bar on the active row's left edge | Move the rows the selection touches: a line between two rows shows where they would go, and letting go moves them there, in their order, as one step of undo. Held past the top or bottom, scroll that way. Over the rows held, nothing moves; Escape lets go. Refused while the view is sorted or grouped, on a read-only table, and over a paged source next to a row not loaded yet or past the last row while the count is not known. Hidden while a cell is edited |
| Click a group row | Open or close the group |
| Click a column title | Sort by it: ascending, descending, then not at all |
| Drag a column title | Move the column |
| Drag a column's right edge | Resize it |
| Double click a column's right edge | Fit it to the text it shows |
| Drag a row number's bottom edge | Resize the row, or every row selected with it; Escape puts the heights back |
| Double click a row number's bottom edge | Fit the row to its line again |
| Wheel, scrollbars | Scroll |
| Secondary click on a column title or a cell | Open the menu: sort ascending or descending, clear the sort, filter the column, clear its filter, open the filter builder, clear all filters, pin the columns up to this one, unpin, fit the column, wrap its text, fit rows to their text, hide it, show hidden columns, cut, copy, paste, insert a row above or below, delete rows, fill down, and, on a cell whose change was not saved, put back the saved value. A cell outside the selection becomes the selection first |
| In a filter menu | Choose a condition, check or uncheck values (each with the rows it keeps), Select all, Clear, Apply. A press outside closes it |
| In the filter builder | Switch a group between All and Any, add a condition or a group, choose a condition's column and kind, remove parts, Apply |
| Clear filters, in the status bar | Clear every column condition and the built filter |

## Actions without a key

A host can bind these or put them in its own menus. They act on the column last opened with a secondary click, or else on the active cell's column: `SortAscending`, `SortDescending`, `ClearSort`, `AddToSort` (the column becomes the last key, ascending), `RemoveFromSort`, `PinThroughColumn`, `UnpinColumns`, `FitColumn`, `HideColumn`, `ShowAllColumns`, `ClearColumnFilter`, `ClearFilters`, `BuildFilter`. `FitAllColumns` fits every shown column to the grid's width, and `KeepColumnsFitted` turns fitting again on each change of width on or off. `RenameColumn` opens a field over the title, when the host allows renaming: Enter renames and Escape lets it go. `DescribeColumn` shows the active cell's column's tooltip at once: its full title and description. `DescribeCell` shows the active cell's whole text in a tooltip at once. `DismissFailure` acts on the active cell: it puts back the saved value of a cell whose change the host could not save. `CopyLoadFailure` copies the whole reason a paged source last failed to load rows, as the load banner's "Copy" button does; the cell menu offers it as "Copy load error" while loads fail.
