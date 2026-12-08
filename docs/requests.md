# Requests to other repositories

What Isonomic Grid needs from repositories it does not own. Each is written to be filed as it stands. The requests to the component library are worked on in that repository directly; G4 is filed.

## To Isonomic UI

### G1. An HTML flavor on the clipboard, read and write

**Need.** Copy a range as an HTML table as well as tab-separated text, and read an HTML table on paste. Spreadsheets prefer the HTML flavor and lose types and line breaks without it.

**Today.** The clipboard carries text with attached metadata, images and file paths. The grid writes tab-separated text and parses the same on paste.

**Shared with** Isonomic Editor's request R5.

### G5. Open a scrolling menu at its first entry

**Need.** An option on a popup menu to open a scrolling menu at its first entry, rather than with its first checked entry at the top. The grid's cell and column menu is a list of commands, two of which are checked to show the column's sort; in a window shorter than the menu, it should open with "Sort ascending" in view whichever direction is checked.

**Today.** A scrolling menu always scrolls as it opens so that its first checked entry (after the first) is the top one, as a picker opens on its current value. On a column sorted descending in a short window, the grid's menu opens with "Sort ascending" scrolled out above, until the user scrolls back. The grid keeps the entries checked so that assistive technology hears the current sort.

## To the SDK

### G4. Reserve a `grid` module in the app crate

Filed as isonomic-org/isonomic-sdk#72.

**Need.** A feature-gated, empty `grid` module in the SDK's app crate, as the `editor` module already is, to hold the data source that reads a table through the SDK: windowed results, seek paging, group paths and live updates for the visible window only.

**Why now.** It fixes the name and the feature flag before anything depends on them. The module stays empty until the grid's windowed sources are built.

**Note.** The SDK and this engine are both GPL-3.0-or-later since 28 Nov 2026, so the licence no longer decides this. To keep the SDK free of engine dependencies, the adapter should still live where both are already linked, not in the SDK.
