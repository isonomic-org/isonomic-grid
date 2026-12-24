# Integrating Isonomic Grid

How an app puts a grid on screen, drives it and saves what the user changed. Every item named here is documented in its crate (`cargo doc --no-deps --open`), and each crate's front page has an example that runs as a test. `crates/grid-gpui/examples/demo.rs` does all of the steps below in one file.

## Depend on it

Take the crates from git, pinned to a release tag (or to a commit of `main`):

```toml
[dependencies]
grid-core = { git = "https://github.com/isonomic-org/isonomic-grid", tag = "v1.1.0" }
grid-gpui = { git = "https://github.com/isonomic-org/isonomic-grid", tag = "v1.1.0" }
# As needed: grid-formats (delimited text, parsing), grid-query (headless queries),
# grid-interact (selection types), grid-layout (geometry).
```

- **One component library.** `grid-gpui` reaches Isonomic UI through the `ui` crate, pinned at one revision in `crates/ui/Cargo.toml`, by the library's address `https://github.com/isonomic-org/isonomic-ui-kit`. The app must build with the same revision from the same address, or Cargo builds two copies of it (or refuses to build) and the grid's types do not match the app's. See [One copy of the component library](#one-copy-of-the-component-library).
- **Faster backend.** The `fast` feature of `grid-gpui` builds on the component library's optional faster backend. Turn it on for the whole build or not at all.
- **System packages.** On Linux the view needs the usual windowing, font and Vulkan development packages. The headless crates need none.

## One copy of the component library

Cargo tells sources apart by their address and patches only the address a patch names. The library's earlier address, `https://github.com/isonomic-org/isonomic-ui`, is another source to Cargo though it leads to the same repository, and a patch cannot point an address at itself.

Name the library by its current address at the grid's revision (the `rev` in `crates/ui/Cargo.toml` of the grid's commit), and, for as long as any dependency still names the earlier address, patch that address to the same revision:

```toml
[dependencies]
isonomic-ui = { git = "https://github.com/isonomic-org/isonomic-ui-kit", rev = "<the grid's ui revision>" }

[patch."https://github.com/isonomic-org/isonomic-ui"]
isonomic-ui = { git = "https://github.com/isonomic-org/isonomic-ui-kit", rev = "<the grid's ui revision>" }
```

To build the library at another revision than the grid's, or from a checkout of one's own, point both addresses at the same place, which then must not be either address itself, such as a local checkout:

```toml
[patch."https://github.com/isonomic-org/isonomic-ui-kit"]
isonomic-ui = { path = "../isonomic-ui-kit/crates/ui" }

[patch."https://github.com/isonomic-org/isonomic-ui"]
isonomic-ui = { path = "../isonomic-ui-kit/crates/ui" }
```

The library also keeps its own copies of two GPUI crates: its macros find the library through one, and the other wraps right-to-left paragraphs in reading order. A patch counts only in the workspace being built, so the app names both, at the same revision:

```toml
[patch.crates-io]
gpui-pre-macros = { git = "https://github.com/isonomic-org/isonomic-ui-kit", rev = "<the grid's ui revision>" }
gpui-pre = { git = "https://github.com/isonomic-org/isonomic-ui-kit", rev = "<the grid's ui revision>" }
```

`cargo tree -e normal --prefix none --no-dedupe | grep '^isonomic-ui v' | sort -u` then shows one line. `qa/host/` is such a host, with a dependency that still names the earlier address; `qa/host/check.sh` checks it builds one copy, and CI runs it.

## Put a grid on screen

```rust
grid_gpui::init(cx);                                   // once, binds the keys
let state = cx.new(|cx| GridState::new(table, cx));    // the data and the view of it
let grid = cx.new(|cx| GridView::new(state.clone(), cx)); // the element that draws it
```

The table comes from `grid_core::Table::new` with `ColumnSpec`s and `push`, or from `grid_formats::import_delimited`, which infers the types and names the columns `c0`, `c1`, … with the header line as their titles. To keep the app's own column IDs, types and formats, use `import_delimited_with`:

```rust
use grid_formats::{ImportColumn, ImportOptions, import_delimited_with};
let options = ImportOptions::new(',').columns(vec![
    ImportColumn::named("Amount", ColumnSpec::new("amount", "", ColumnType::Decimal)
        .format(Format::Currency { symbol: "$".into(), decimals: 2 })),
    ImportColumn::at(0, ColumnSpec::new("name", "Name", ColumnType::Text)),
    ImportColumn::named("Joined", ColumnSpec::new("joined", "", ColumnType::Text)).inferred(),
]);
let table = import_delimited_with(&csv, &options)?;   // Err(ImportError) says what is wrong
```

Columns are found by header (trimmed, ignoring case and accents) or by position; columns not named are left out. A field that does not parse refuses the import with its row and column, or with `bad_fields: BadField::Null` leaves the cell empty. Set `headers: false` for text with no header line. `ColumnSpec` carries the type, the display `Format`, the choices, `editable`, and `Rule`s (required, at least, at most, most characters) that every edit, paste and fill is checked against.

Name the grid for screen readers with `grid.update(cx, |grid, _| grid.set_accessible_name("Invoices"))`; it says "Table" otherwise. While assistive technology is connected the grid gives its titles and the cells in view as nodes of the accessibility tree; `describe_for_assistive_technology(true, cx)` and `accessible_nodes()` let a host's tests read the same without one. Shift+F10 and the Menu key open the cell and column menu.

## Drive it

Everything goes through `GridState`, inside `state.update(cx, |state, cx| …)`. Columns are addressed by their visible position, rows by their position in the view, and anything kept across changes by `RowId` and `ColumnId`.

| To | Call |
|---|---|
| Sort | `sort(column, Some(Direction::Descending), cx)`, or `sort_by(column, cx)` to cycle as a header click does |
| Filter one column | `set_column_filter(&id, Some(Condition::…), cx)`; `try_column_filter` says why it refuses |
| Filter with nested groups | `set_filter_tree(Some(FilterTree::…), cx)` |
| Search | `set_search("text", cx)` |
| Density | `set_density(Density::Compact, cx)` (or `Normal`, `Comfortable`) |
| Group | `group_by(vec![id], cx)`, `toggle_group(row, cx)` |
| Set the whole view | `set_view_state(&saved, cx)`, or `set_query(ViewQuery { … }, cx)` for the query alone |
| Select | `click(Cell { row, column }, extend, add, cx)`, `select_all(cx)`, `selected_rows()` |
| Edit | `set_cell_text(row, column, "text", cx)`, or `begin_edit`, `edit_line`, `commit_edit` as the editor does |
| Rows | `insert_row(below, cx)`, `delete_rows(cx)`, `move_rows_by(down, cx)`, `move_rows(to, cx)`; `row_move_refusal()` and `is_read_only()` say whether rows can move |
| Undo | `undo(cx)`, `redo(cx)` |
| Read | `row_count()`, `cell_text(row, column)`, `row_id(row)`, `table()`, `status_text()` |
| Export | `export_text(ExportOptions::file())` |
| Copy and paste | The keys and the cell menu do it. A host's own clipboard: `copy_cells(cx)` gives a `Copied` with the text (`export.text`) and the typed payload (`payload()`); `paste(&text, payload, cx)` prefers the payload when it was copied with that text, and `paste_text`, `paste_clip` take one or the other |

Relative date filters ("this week") need the host's day: call `set_filter_context(FilterContext { today, utc_offset_minutes, week_start }, cx)` at start-up and when the day changes.

## Listen and save

Subscribe to the state's `GridEvent`s:

- `Changed`: the rows shown changed. Call `take_changes()` and write the `Change`s it returns to the app's store; each comes once, oldest first, and `Change::inverse` gives the edit that takes it back.
- `SelectionChanged`, `ColumnsChanged`: for toolbars and inspectors.
- `Refused(reason)`, `Notice(text)`: show them to the user.
- `Computing(_)`: a big table's query runs in the background: [`docs/integration-background.md`](docs/integration-background.md).

A host whose store answers later calls `send_changes(cx)` instead of `take_changes()`. It returns an `Outgoing`: the same changes, under a `Ticket`. The cells they set show as pending until the host answers with `settle_changes(ticket, Ok(()), cx)`, or with `Err(reason)` when the store refused them. Refused cells keep the value the user typed, are marked failed, and the status bar says "Not saved: reason" while one is active; `dismiss_failure(row, column, cx)`, `dismiss_failures(cx)` or "Put back the saved value" in the cell's menu restores the value the store still holds. Rows a refused batch added, deleted or moved are put back at once. Putting back is not a step of undo and is not handed to the host again. Batches are answered on their own, in any order; `unsaved()` counts those not answered yet, and `failure(row, column)` gives a cell's reason. A newer value given to `receive` replaces a failure.

Typing over a failed cell clears its failure: the new value is newer than anything sent, so the cell has no failed mark (and nothing to put back) until that edit is sent; the next `send_changes` marks it pending again, and only that batch's answer can mark it failed. A host that calls `take_changes()` instead is taken to save what it gets without a ticket: the pending and failed marks of the cells it hands over are dropped, and answers to batches sent before no longer mark those cells or change them.

Changes made by someone else go in with `receive(&edits, now_ms, cx)`. They are not steps of this view's undo, they are not handed back by `take_changes`, and the cells they change flash. The grid keeps no clock: pass the host's time in milliseconds, and call `tick(now_ms, cx)` until it returns `false` (`next_expiry` says when). `set_flash_ms(0, cx)` turns the flash off for reduced motion.

## Save the view

`view_state()` returns a `GridViewState`: the columns shown, in order, with their widths, the pinned columns, the `ViewQuery` (sort, search, grouping, aggregates, open groups), the column filters, the filter builder's tree, the active cell by row ID (on a pivot, its row by keys too: see the pivot guide), the selected ranges, the pinned rows and the first row and column scrolled to. It serializes, so an app keeps several per table as named views. `set_view_state(&saved, cx)` shows one over the table as it is then and returns what it left out (`Skipped`): columns the table no longer has, filters that no longer fit their column, a filter tree or query that no longer runs (the query falls back to its filter alone), an active cell whose row is gone, a range corner or the row scrolled to that is gone (over a paged source, found among the rows loaded when the view is restored; pinned rows are clipped to the rows known then). It never refuses. Relative date filters need the host's day, so call `set_filter_context` before restoring a view that has them. Save on `GridEvent::ColumnsChanged` (columns moved, hidden, shown, resized or pinned) and `GridEvent::Changed` (the query or the rows).

## Trees, header groups and pivots

Rows shown as a tree by a column of parents, groups of columns under shared titles, and pivots the user opens, orders and drills into, with how to save and restore them: [`docs/integration-pivot.md`](docs/integration-pivot.md).

## Master and detail

```rust
view.update(cx, |view, _| view.set_detail(|id, window, cx| order_lines(id, window, cx)));
state.update(cx, |state, cx| state.set_detail_rems(Some(12.0), cx));
```

Rows then show an arrow at the start of their first cell (not where it is a yes-or-no box); a press on it, Alt+Enter, or Alt+Right / Alt+Left on a row with no tree of its own opens the band under the row, with the host's element for that row's ID in it. `set_detail_open(id, open, cx)`, `is_detail_open(id)` and `toggle_detail(row, cx)` do the same from code. The band is held by row ID, so it stays with its row through sorting and filtering; pinned rows show none. The grid names the band's region for assistive technology; the element inside it describes itself.

## Colors of its own

```rust
view.update(cx, |view, cx| {
    view.set_theme(GridTheme { stripe: Some(stripe), header_background: Some(band), ..Default::default() }, cx)
});
```

`GridTheme` gives one grid colors over the component library's theme: the cells' background and text, the titles' text and background, lines, selection, the active cell, the refused-edit rule, hover and press, changed and pending cells, group rows, and stripes behind every second row. A color left `None` is the library theme's and follows it when it changes; `GridTheme::default()` goes back to the library's alone. Menus, bars, pickers and the status bar keep the library's theme. `drawn_theme(cx)` gives the colors the grid draws with now, to match what the host draws beside it (its `hover` and `pressed` are a group row's; titles wash their own background), and `drawn_wash(row, column)` what a test's last frame drew behind a cell for its row.

## Rows that live elsewhere

Rows in a database or behind a service, fetched as they are shown, with edits, undo, checklists, find, copy and export through the source: [`docs/integration-paged.md`](docs/integration-paged.md).

## Without a window

For servers, agents and tests, the headless crates answer the same `ViewQuery`: `grid_query::MemorySource` runs it over a table (`view`, or the `DataSource` trait's `fetch` for one window and one group at a time) and takes `Edit`s all or nothing. `grid_interact::EditLog` gives undo over any `DataSource`. `grid_query::PagedRows` is the window over a `PagedSource` that the view uses: `show` the rows wanted, `poll` when the source has answers, `send` edits, `ask_facet`, `ask_find` and `gather` for what lies beyond the rows loaded. `ViewQuery` and everything in it serialize, so a saved view, an agent's request and a remote fetch are the same data.

## What holds

- Every input yields a valid state or an error value; nothing panics on data, paste or edits.
- Row IDs are stable and never reused, so selection and expansion follow rows through sorting and filtering.
- Nulls sort last in both directions; not-a-number sorts after numbers and before nulls; ties break by row ID; search ignores case and accents; date-times are UTC; aggregates skip nulls.
- The limits in `grid_core::limits` and `grid_core::Limits` (columns, cell size, paste size, rows exported, find matches, filter depth) truncate or refuse past their bounds.

## Not in v1

For a paged source: the items listed under "Not for paged sources yet" in [`docs/integration-paged.md`](docs/integration-paged.md). A host that keeps its rows in memory loads them into a `Table` and saves through `take_changes` or `send_changes`. `docs/status.md` has where things stand.
