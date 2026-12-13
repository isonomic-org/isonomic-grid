# Isonomic Grid 1.0.0

13 December 2026. The first stable release of Isonomic Grid: data tables for Rust apps built on the Isonomic UI component library, with a headless engine underneath that runs without a window.

Its code is that of 1.0.0-rc.15. `CHANGELOG.md` lists every change since the first release candidate; this page says what 1.0 holds, what it promises and what it leaves for later.

## Take it

```toml
[dependencies]
grid-core = { git = "https://github.com/isonomic-org/isonomic-grid", tag = "v1.0.0" }
grid-gpui = { git = "https://github.com/isonomic-org/isonomic-grid", tag = "v1.0.0" }
```

Build the component library at the revision the grid names in `crates/ui/Cargo.toml`, so the app has one copy of it; `INTEGRATION.md` has the stanzas and the rest of the steps.

## What is in it

- **Data and queries.** Typed columns, an in-memory source and a `DataSource` trait for any other, behind one plain-data `ViewQuery`: filter, search, sort, grouping, aggregates, expansion, tree data and pivots, all under one set of semantics (`docs/spec/semantics.md`). Bitmap filters, dictionary-ranked text and a stable radix sort keep a million rows quick; from 100,000 rows the work runs off the window's thread.
- **Sources that page.** `PagedSource` for data held elsewhere: rows fetched as they come into view, within a budget; sort, filter and search run by the source; grouping, aggregates, trees, pivots, find, checklists, copy and export asked of it; paging by key.
- **The view.** One element drawing the visible cells, 64-bit scrolling, pinned columns and rows, columns that resize, move, hide and fit, a header of several levels, master and detail bands, density, striped rows and a grid's own colors. Pointer and keyboard throughout (`docs/keys.md`), a context menu, a search bar, a find bar, column filter menus with live checklists, a filter builder and a status bar with the selection's figures. Titles, cells, the menu and fields are given to assistive technology.
- **Editing.** In-cell editors with choice lists and a month of days, paste, cut, fill with series, range clear, rows added, deleted and dragged, column rules, read-only cells, and undo that puts everything back. Edits go to the source all or nothing; a store that answers later gets them with a ticket, and the grid shows pending and failed cells until it does.
- **Formats.** Delimited import and export, typed parsing and number formats, and a typed clipboard payload that a paste into the same or another grid keeps exactly.
- **Saved views.** `GridViewState`: columns, widths, pins, the query, filters, the active cell, selected ranges, pinned rows and the scroll, serialized and restored over the table as it is then.

## What 1.0 promises

From 1.0.0 the crates follow semantic versioning. `README.md` (Stability) has the details: the enums and structs that may grow and how to build and match them, saved views that read across 1.x versions, the shared semantics, the oldest toolchain (Rust 1.98) and what is not covered (hidden items, the wording of messages, pixel output, performance numbers).

## Tested on

- The workspace's tests, the documentation's examples and a small host that builds one copy of the component library, on every pull request (Linux).
- The end-to-end run, which drives every feature of the demo and the playground through the window's own input: nightly on GitHub's Linux and Windows machines, and on macOS for release pull requests and by hand (`qa/ci/README.md`).
- A performance baseline at 100,000 and 1,000,000 rows (`docs/perf-baseline.md`, `cargo xtask perf`).

## Known limits

- **Frame time.** The mean frame while scrolling a million rows is about 4 ms on the baseline machine, but the 99th percentile frame is 8 to 10 ms when a screen of new text comes in, over the 6 ms budget (`docs/perf-baseline.md`).
- **Accessibility in tests.** Test windows do not build the accessibility tree, so the tests read the grid's own description of the nodes it gives (`docs/requests.md`, G9).
- **Styling.** Row and cell styles by rule (`docs/spec/view.md`) are not built yet; the library parts the grid opens (menus, bars, pickers, the status bar) keep the component library's theme.
- **Later in 1.x.** Named filters and aggregates and a registry of custom column types (`ColumnSpec::type_name` is kept for it) can come as new variants and fields, without a break.
