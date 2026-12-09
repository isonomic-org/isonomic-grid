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

## Rows that live elsewhere

When the rows are in a database or behind a service, the app implements `grid_core::PagedSource` and the grid fetches what it shows:

```rust
let state = cx.new(|cx| GridState::paged(Box::new(source), cx));   // or paged_with(source, PagedConfig { … }, cx)
// When the source has an answer, and again later while poll_source returns true
// (rows are still owed, or a failed fetch waits to be tried again):
state.update(cx, |state, cx| state.poll_source(now_ms, cx));
```

- **The source.** `schema` and `capabilities` describe it. A schema with more columns than the column limit (2,000 by default) is refused, not cut: the grid shows no column, and the first `poll_source` emits `Refused("could not show the columns: …")`. `start(id, request)` takes a `Fetch` (a `ViewQuery` and a range of rows, or, when `Capabilities::seek` is set, up to a number of rows `After` or `Before` a row ID in the query's order, as a keyset index answers; jumps still come as ranges, and an `UnknownRow` answer to a page by key is asked again by range) or an `Apply` (a batch of edits) and returns at once; the app runs it however it likes. `poll` hands back the answers that are in, each under its `id`. `cancel(id)` says an answer is no longer wanted. `SourceRequest`, `SourceReply`, `PageRequest`, `PageRow`, `Edit`, `Change`, `SourceError`, `Skipped`, `GridEvent`, `Lookup`, `Density`, `PivotRowRef`, `grid_query::Answer` and `grid_formats::ImportError` and `BadField` may gain variants in a minor version: end a match on them with `_ =>`, and answer a request of a kind you do not know with an error, for example `SourceReply::Page(Err(SourceError::Unsupported("this request")))`. The grid takes a reply of another kind than the request waits for as that request failing with the reply's error (or `Unsupported` when it holds none), so nothing waits for good. `changes` lists what other parties changed, or `Change::Reset`. Answer with `Page::new(rows, count)` (and `with_totals`, `with_tree`); structs that may gain fields are built with `new` or, when they have a `Default`, end in `..Default::default()`.
- **Nothing waits.** Each frame the grid asks for the rows on screen, the pinned rows and a margin, in blocks, a few requests at a time. Rows not yet loaded draw as placeholders and have no ID (`is_row_loaded`, `is_loading`). Rows pinned at the bottom are fetched once the end is known; until then they are placeholders too. Blocks are kept up to `PagedConfig`'s budget of rows and bytes.
- **Counts.** A page says `Count::Exact`, `AtLeast` or `Unknown`; `row_total()` gives what is known. Without an exact count the grid grows as pages arrive and takes a page shorter than asked as the end.
- **The query.** Sort, filter, search, grouping and aggregates work as above and are run by the source, which must follow the semantics under "What holds". A stage its capabilities leave out (`group` and `aggregate` included) is refused with `GridEvent::Refused`.
- **Groups and aggregates.** With `group_by`, a `Fetch` names a level by `group_path`: empty for the top level, answered with `PageRow::Group` rows (key, count of data rows, the query's aggregates), and the keys of an open group from the top for its rows, windowed by range like flat rows, with the level's own count. Every `Page` carries `totals`, the aggregates over the level's data rows; at the top level they are the view's totals (`total_text`). Group rows draw as on a table; `toggle_group` opens and closes a group by its keys, fetching or dropping its rows. `aggregate_text(row, index)` and `total_text(index)` give the figures in the format of the column each reads (durations as durations, counts as plain numbers). `MemorySource::fetch` answers all of this, so `Immediate` and `DelayedSource` stand in for a real source in tests. Over a grouped view, cell edits of loaded rows work as in a flat one; row edits and copies that fetch are refused with the reason.
- **Edits.** A batch is one `Apply`, which the source takes all or nothing and answers with the `Change`s. Cells show the new value at once and are marked pending; a refusal emits `Refused("not saved: …")` and leaves the cells on the values refused, marked failed with the source's reason (`failure`, `active_failure`), until `dismiss_failure` or `dismiss_failures` puts back what the source holds, the cell is typed again, or the source gives it a value. A host that wants the old values back at once calls `dismiss_failures` on that event. Undo and redo send the inverse edits the same way, for cells and rows; a refused one emits `Refused("could not undo: …")` and keeps its step, and its cells stay marked failed on the values it tried to set until dismissed, which puts back the source's value. Undo and redo go one at a time: while the source has not answered one, the next is refused with the reason and nothing is sent. Only loaded rows can be edited, and a row is added, or rows moved, only next to a loaded row (otherwise the insert or move is refused); rows are moved to the end only once the count is exact. Row inserts, deletes and moves show once the source confirms them, and their step is what the source answered: a deleted row comes back under its ID where it was. Until then the step cannot be undone, and undo is refused with the reason. A cell someone else changed while an edit to it waits ends as the source has it. `take_changes` and `send_changes` hand back nothing: the source is the store.
- **Checklists and find.** Set `Capabilities::facet` and `find` and answer `SourceRequest::Facet` (a column's distinct values with counts, under the query's filter and search, at most `limit`, saying when some were left out) and `SourceRequest::Find` (the next or previous cell, in reading order through the query's result, whose text holds the needle, wrapping, with its place and the count) with `SourceReply::Facet` and `SourceReply::Found`. Match as search does: ignoring case and accents, in text and choice labels; `grid_query::semantics::check_lookups` checks your answers against the shared cases. A `DataSource` answers them with its `facet` and `find` methods, which `Immediate` passes on. Without the capabilities the menu shows no checklist and says why, and find looks through the loaded rows only and says so.
- **Copy, export and select-all.** A copy or export that fetches keeps the columns shown when it was asked, and a find's match lands on its own column, even if columns move or hide before the source answers; a match past the rows known, under a count that is not exact, is gone to and loaded. A copy whose range holds rows not loaded fetches them in pages and then writes the clipboard; `copy_cells_with(cx, done)` and `export_text_with(options, cx, done)` hand the text to `done` once every row is in, or why there is none. All or nothing; at most `PagedConfig::max_gather_rows` (100,000) rows and the cache's byte budget, past which the first rows are copied and a notice says so. `export_text` on a paged grid holds no rows. Clear, cut, fill, paste and deleting rows over rows not loaded are refused. Gathered rows are held apart from the cache, within a budget of the same size, so a copy can briefly hold about twice the cache budget, plus the clipboard text. A copy takes what is shown: a loaded cell marked failed gives the value that was refused.
- **Not for paged sources yet.** Row edits, and copies or exports of rows not loaded, in a grouped view (refused with the reason; cell edits of loaded rows work), edits over rows not loaded, and `receive` (use the source's `changes`).

`poll_source` keeps returning true while a facet, a find or a copy waits for the source. `grid_core::Immediate` turns any `DataSource` into a `PagedSource`, and `grid_query::DelayedSource` puts one behind a delay on a clock a test moves, so an app's tests need no timer. `crates/grid-gpui/examples/paged.rs` is a source of ten million rows written out in full.

## Without a window

For servers, agents and tests, the headless crates answer the same `ViewQuery`: `grid_query::MemorySource` runs it over a table (`view`, or the `DataSource` trait's `fetch` for one window and one group at a time) and takes `Edit`s all or nothing. `grid_interact::EditLog` gives undo over any `DataSource`. `grid_query::PagedRows` is the window over a `PagedSource` that the view uses: `show` the rows wanted, `poll` when the source has answers, `send` edits, `ask_facet`, `ask_find` and `gather` for what lies beyond the rows loaded. `ViewQuery` and everything in it serialize, so a saved view, an agent's request and a remote fetch are the same data.

## What holds

- Every input yields a valid state or an error value; nothing panics on data, paste or edits.
- Row IDs are stable and never reused, so selection and expansion follow rows through sorting and filtering.
- Nulls sort last in both directions; not-a-number sorts after numbers and before nulls; ties break by row ID; search ignores case and accents; date-times are UTC; aggregates skip nulls.
- The limits in `grid_core::limits` and `grid_core::Limits` (columns, cell size, paste size, rows exported, find matches, filter depth) truncate or refuse past their bounds.

## Not in v1

For a paged source: edits over rows not loaded and the items listed under "Rows that live elsewhere". A host that keeps its rows in memory loads them into a `Table` and saves through `take_changes` or `send_changes`. Theming of the grid apart from the component library's is not built. `docs/status.md` has where things stand.
