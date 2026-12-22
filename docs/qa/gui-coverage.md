# Features and the window tests that drive them

Each built feature of the view has at least one `#[ui::test]` in
`crates/grid-gpui/tests` that opens the grid in a headless window and
works it with keys, typing and the pointer, deciding by the grid's
state. `every_action_is_driven.rs` fails when an action has no test that
presses one of its keys or its menu entry; for an action with neither,
the test binds a key as a host would and presses it.

| Feature | Tests |
|---|---|
| Painting only the cells in view, shaping text across frames | `view.rs` |
| Moving with keys, jumps to the ends, whole rows and columns | `keys.rs`, `view.rs` |
| Ranges by Shift with arrows, Home, End and the page keys | `keys_select.rs`, `keys.rs` |
| Ranges by dragging, scrolling past the edge | `view.rs` |
| Selection held by row through sorts, moves and filters | `view.rs`, `held_by_id.rs` |
| Rows chosen with a column of boxes | `row_checks.rs`, `checkbox.rs` |
| Sorting from a title, the context menu, the menu key | `view.rs`, `columns.rs`, `accessibility.rs`, `keys_select.rs` |
| Columns resized, moved, hidden, shown, pinned and fitted | `columns.rs`, `view.rs` |
| Header groups | `header_groups.rs` |
| Scrollbars, a million rows | `view.rs` |
| Densities | `density.rs` |
| Cursors and hover | `cursor.rs` |
| Colors over the theme, striped rows | `theme.rs` |
| Editing in the cell, refusals, undo and redo | `editing.rs`, `editors.rs`, `formats.rs` |
| Choice lists and dates under the editor | `editors.rs` |
| Copy, cut and paste, typed payloads | `clipboard.rs`, `editing.rs` |
| Fill handle, fill down and right | `fill_handle.rs` |
| Rows added, deleted and moved; dragging rows | `rows.rs`, `row_drag.rs`, `row_drag_paged.rs` |
| Read-only tables | `read_only.rs`, `read_only_paste.rs` |
| Column filter menus, checklists, dates, the filtered mark | `filter_menus.rs`, `filter_dates.rs`, `filter_mark.rs`, `filter_placement.rs` |
| Clearing one column's filter | `keys_select.rs` |
| Cell and column menu entries: sort, filter, pin, fit, hide, show, rename, insert, delete, rows, clipboard, the saved value put back | `menu_entries.rs`, `columns.rs`, `read_only.rs`, `saving.rs` |
| Filter row, filter tab, filter sections | `filter_row.rs`, `filter_panel.rs`, `filter_sections.rs` |
| Column panel | `column_panel.rs` |
| Search options, find bar closing, status bar buttons, builder Cancel | `search_options.rs`, `bar_buttons.rs` |
| Pages of rows and their buttons | `pagination.rs`, `pager_buttons.rs` |
| Hidden and trimmed rows | `hidden_rows.rs` |
| Empty states, new-row line, load errors and retry | `empty_state.rs`, `new_row.rs`, `load_errors.rs` |
| Links, cell tips, header tips, painters | `links.rs`, `cell_tips.rs`, `cell_tips_keys.rs`, `header_tips.rs`, `cell_painters.rs` |
| Multi-sort, fixed sort, sort by value | `multi_sort.rs`, `fixed_sort.rs`, `sort_by_value.rs` |
| Derived columns, named functions | `derived.rs`, `named_functions.rs` |
| Renaming, adding, retyping and deleting columns | `rename.rs`, `schema_ops.rs`, `types.rs` |
| The filter builder | `builder.rs` |
| Search bar, find bar, status bar | `keys.rs`, `bars.rs`, `filter_find.rs` |
| Grouping and group rows | `view.rs`, `paged_groups.rs` |
| Master and detail | `detail.rs`, `detail_arrow.rs`, `detail_pivot.rs` |
| Tree data | `tree.rs`, `paged_tree.rs` |
| Pivot | `pivot_table.rs`, `pivot_rows.rs`, `pivot_drill.rs`, `pivot_order.rs`, `pivot_saved.rs`, `pivot_paged.rs` |
| Changes from elsewhere, pending and failed marks | `live.rs`, `changes.rs`, `saving.rs` |
| Saved views | `view_state.rs`, `view_keeps.rs` |
| Paged sources | `paged*.rs` |
| Background work on large tables | `background*.rs` |
| Assistive technology | `accessibility.rs` |
| A whole session: import, edit, filter, group, export | `app_flow.rs` |

Random sequences of these, undone with the keys, must restore the
table: `prop_view.rs` (`docs/qa/properties.md`).
