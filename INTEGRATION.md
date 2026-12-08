# Integrating Isonomic Grid

How an app puts a grid on screen, drives it and saves what the user changed. Every item named here is documented in its crate (`cargo doc --no-deps --open`), and each crate's front page has an example that runs as a test. `crates/grid-gpui/examples/demo.rs` does all of the steps below in one file.

## Depend on it

Take the crates from git, pinned to a commit of `main` (or to a release tag once one is cut):

```toml
[dependencies]
grid-core = { git = "https://github.com/isonomic-org/isonomic-grid", rev = "<commit>" }
grid-gpui = { git = "https://github.com/isonomic-org/isonomic-grid", rev = "<commit>" }
# As needed: grid-formats (delimited text, parsing), grid-query (headless queries),
# grid-interact (selection types), grid-layout (geometry).
```

- **One component library.** `grid-gpui` reaches Isonomic UI through the `ui` crate, pinned at one revision in `crates/ui/Cargo.toml`. The app must build with the same revision, or Cargo links two copies and the grid's elements do not fit the app's windows.
- **Faster backend.** The `fast` feature of `grid-gpui` builds on the component library's optional faster backend. Turn it on for the whole build or not at all.
- **System packages.** On Linux the view needs the usual windowing, font and Vulkan development packages. The headless crates need none.

## Put a grid on screen

```rust
grid_gpui::init(cx);                                   // once, binds the keys
let state = cx.new(|cx| GridState::new(table, cx));    // the data and the view of it
let grid = cx.new(|cx| GridView::new(state.clone(), cx)); // the element that draws it
```

The table comes from `grid_core::Table::new` with `ColumnSpec`s and `push`, or from `grid_formats::import_delimited`, which infers the types and names the columns `c0`, `c1`, … with the header line as their titles. `ColumnSpec` carries the type, the display `Format`, the choices, `editable`, and `Rule`s (required, at least, at most, most characters) that every edit, paste and fill is checked against.

## Drive it

Everything goes through `GridState`, inside `state.update(cx, |state, cx| …)`. Columns are addressed by their visible position, rows by their position in the view, and anything kept across changes by `RowId` and `ColumnId`.

| To | Call |
|---|---|
| Sort | `sort(column, Some(Direction::Descending), cx)`, or `sort_by(column, cx)` to cycle as a header click does |
| Filter one column | `set_column_filter(&id, Some(Condition::…), cx)`; `try_column_filter` says why it refuses |
| Filter with nested groups | `set_filter_tree(Some(FilterTree::…), cx)` |
| Search | `set_search("text", cx)` |
| Group | `group_by(vec![id], cx)`, `toggle_group(row, cx)` |
| Set the whole view | `set_query(ViewQuery { … }, cx)`; read it back with `query()` to save a view |
| Select | `click(Cell { row, column }, extend, add, cx)`, `select_all(cx)`, `selected_rows()` |
| Edit | `set_cell_text(row, column, "text", cx)`, or `begin_edit`, `edit_line`, `commit_edit` as the editor does |
| Rows | `insert_row(below, cx)`, `delete_rows(cx)`, `move_rows_by(down, cx)` |
| Undo | `undo(cx)`, `redo(cx)` |
| Read | `row_count()`, `cell_text(row, column)`, `row_id(row)`, `table()`, `status_text()` |
| Export | `export_text(ExportOptions::file())` |

Relative date filters ("this week") need the host's day: call `set_filter_context(FilterContext { today, utc_offset_minutes, week_start }, cx)` at start-up and when the day changes.

## Listen and save

Subscribe to the state's `GridEvent`s:

- `Changed`: the rows shown changed. Call `take_changes()` and write the `Change`s it returns to the app's store; each comes once, oldest first, and `Change::inverse` gives the edit that takes it back.
- `SelectionChanged`, `ColumnsChanged`: for toolbars and inspectors.
- `Refused(reason)`, `Notice(text)`: show them to the user.

Changes made by someone else go in with `receive(&edits, now_ms, cx)`. They are not steps of this view's undo, they are not handed back by `take_changes`, and the cells they change flash. The grid keeps no clock: pass the host's time in milliseconds, and call `tick(now_ms, cx)` until it returns `false` (`next_expiry` says when). `set_flash_ms(0, cx)` turns the flash off for reduced motion.

## Without a window

For servers, agents and tests, the headless crates answer the same `ViewQuery`: `grid_query::MemorySource` runs it over a table (`view`, or the `DataSource` trait's `fetch` for one window and one group at a time) and takes `Edit`s all or nothing. `grid_interact::EditLog` gives undo over any `DataSource`. `ViewQuery` and everything in it serialize, so a saved view, an agent's request and a remote fetch are the same data.

## What holds

- Every input yields a valid state or an error value; nothing panics on data, paste or edits.
- Row IDs are stable and never reused, so selection and expansion follow rows through sorting and filtering.
- Nulls sort last in both directions; not-a-number sorts after numbers and before nulls; ties break by row ID; search ignores case and accents; date-times are UTC; aggregates skip nulls.
- The limits in `grid_core::limits` and `grid_core::Limits` (columns, cell size, paste size, rows exported, find matches, filter depth) truncate or refuse past their bounds.

## Not in v1

The grid's data lives in memory: `GridState` holds a `MemorySource`, and sources that page from elsewhere are not built yet. Editors by type (choice list, date picker, checkbox), dragging rows and the fill handle with the pointer, grouped headers, density and theming are not built. `docs/status.md` has where things stand.
