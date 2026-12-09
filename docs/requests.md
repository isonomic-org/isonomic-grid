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

### G6. Synthetic nodes that hold nodes

Landed in the component library (b63c64c) and adopted.

**Need.** A way for an element's synthetic accessibility children to have children of their own, so a drawn grid can give rows that hold their cells, as table and grid roles expect.

**Today.** `A11ySubtreeBuilder::push_child` adds leaves only. The grid gives its titles and cells as leaves under its own node, each with its row and column index, and no rows.

### G7. A synthetic node as the active descendant

Landed in the component library (b63c64c) and adopted. It takes effect once the drawn element itself holds focus; the grid's frame holds it today, and says the active cell as its value.

**Need.** A way to name a synthetic child as the focused element's active descendant, as `aria_active_descendant` does for a real element, so a screen reader follows the active cell of a drawn grid.

**Today.** The grid sets the active-descendant property on its own node, which is not the focused one, and says the active cell as the focused frame's value.

### G8. Open a context menu from the keyboard

Landed in the component library (b63c64c) and adopted.

**Need.** A way to open the menu that `ContextMenuExt::context_menu` attaches, at a given point, from code, so Shift+F10 and the Menu key open the same menu as a secondary click.

**Today.** The menu opens on a secondary click or a long press only. The grid builds a second `PopupMenu` from the same entries and hangs it under the active cell itself.

### G9. Accessibility in test windows

**Need.** A way to turn accessibility on in test windows and read the tree a frame built, as `debug_a11y_tree_json` gives once a platform has activated it.

**Today.** The test platform never activates accessibility, so the tree is not built in tests. The grid keeps a description of the nodes it gives, on request, and tests read that.

### G10. Accessibility node types under the library's own names

Landed in the component library (762f29a, `isonomic_ui::a11y`) and adopted.

**Need.** The node, rectangle and sort-direction types an element writes into the accessibility tree, re-exported under the library's own names, as `Role` and `Toggled` already are, so a crate need not name the crate underneath.

**Today.** Only `Role`, `Toggled`, `Orientation` and the actions are re-exported; the grid reaches the node, rectangle and sort direction through the framework's re-export of the underlying crate.

### G11. Close a context menu from code

Landed in the component library (ef4cf32) and adopted.

**Need.** `ContextMenuHandle::close`, or the menu closing itself when focus moves out of it by code, so a host that moves focus elsewhere does not leave the menu drawn without the keyboard.

**Today.** The grid opens its menu from the keyboard through `ContextMenuHandle::open_at` (G8). A click outside or Escape closes it, but focus moved by the host's code leaves it open until the next click; the grid's test of that case is ignored until this lands.

## To the SDK

### G4. Reserve a `grid` module in the app crate

Filed as isonomic-org/isonomic-sdk#72.

**Need.** A feature-gated, empty `grid` module in the SDK's app crate, as the `editor` module already is, to hold the data source that reads a table through the SDK: windowed results, seek paging, group paths and live updates for the visible window only.

**Why now.** It fixes the name and the feature flag before anything depends on them. The module stays empty until the grid's windowed sources are built.

**Note.** The SDK and this engine are both GPL-3.0-or-later since 28 Nov 2026, so the licence no longer decides this. To keep the SDK free of engine dependencies, the adapter should still live where both are already linked, not in the SDK.
