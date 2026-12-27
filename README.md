# Isonomic Grid

The data tables engine for Isonomic apps: typed columns, a query pipeline, layout, interaction, formats, and (next) the grid view.

A grid shows a **view query** (columns, filter, search, sort, grouping, aggregates, expansion) over a **data source**. The query is plain data, so a saved view, an agent's request and a fetch from a remote source are the same thing. An in-memory table is one source; the engine and remote services are others behind the same trait.

![A grid of 100,000 rows sorted by revenue, with a selected range](docs/images/grid.png)

![The same rows grouped by city](docs/images/grid-grouped.png)

![The first column and the first and last rows pinned while the rest scrolls](docs/images/grid-pinned.png)

The frames above are the real renderer, run offscreen: `cargo run -p grid-gpui --example screenshot -- grid.png`, with `grouped` or `pinned` after the file name for the other two.

## Layout

| Crate | Role |
|---|---|
| `grid-core` | Values, column types, the columnar table, the view query, the `DataSource` contract. |
| `grid-query` | Filter, search, sort, group, aggregate, flatten; `MemorySource`. |
| `grid-layout` | Row and column axes, pinned regions, 64-bit scrolling, hit testing. |
| `grid-interact` | Active cell and ranges, keyboard navigation, row selection, the edit log, the line being edited in a cell. |
| `grid-formats` | Delimited text in and out, typed parsing and formatting, import with type inference, paste. |
| `grid-derive` | `#[derive(GridRow)]`: a Rust row type as a grid's schema and rows. |
| `grid-arrow` | Optional: standard columnar record batches as a table. The only crate that names the interchange library; no default build includes it. |
| `ui` | The component library, re-exported at one pinned revision. |
| `grid-gpui` | The view: state, one element painting the visible cells, pointer, keyboard, in-cell editing, the clipboard, scrolling and scrollbars, columns that move, hide, pin and fit. |
| `xtask` | Repository checks. |

The view crates need the component library's system dependencies to build; the headless crates do not.

## Use

```rust
use grid_core::*;
use grid_query::MemorySource;

let mut source = MemorySource::new(table);
let query = ViewQuery {
    filter: Some(Filter::Is { column: ColumnId::new("age"), compare: Compare::Ge, value: Value::Int(21) }),
    sort: vec![SortKey { column: ColumnId::new("name"), direction: Direction::Ascending }],
    group_by: vec![ColumnId::new("team")],
    ..Default::default()
};
let view = source.view(&query)?;          // rows to show, in order
// or one window of one group
let page = source.fetch(&FetchRequest::new(query, vec![Value::text("core")], PageRequest::Range(0..50)))?;
```

Putting the grid in an app, driving it and saving what the user changed is in [`INTEGRATION.md`](INTEGRATION.md).

## Try it

```sh
cargo run -p grid-gpui --example demo      # load, sort, filter, select, edit, undo, save
cargo run -p grid-gpui --example playground
```

The demo prints the grid after each step and needs no window; `-- --window` opens it afterwards.

Opens the grid in a window. `cargo run --release -p grid-gpui --example frames` times the grid's share of a frame while it scrolls. Both need the component library's system dependencies; on Linux those are the usual windowing, font and Vulkan development packages.

Keys and pointer gestures are listed in `docs/keys.md`.

## Stability

From 1.0.0 the crates follow semantic versioning: a minor or patch version does not break code that uses the public API as documented, within the room to grow below (a struct with public fields may gain one). The release candidates before it were free to change it. `docs/release-notes-1.0.0.md` says what 1.0.0 holds.

- **Room to grow.** Enums marked `#[non_exhaustive]` (`GridEvent`, `Edit`, `Change`, `SourceError`, `SourceRequest`, `DatePreset`, `Move`, `Hit`, `ViewRow`, `Mark`, `ColumnType`, `Filter`, `Compare`, `AggregateFn` and others) may gain variants, so a match on one ends with a wildcard; a source refuses a filter, compare or aggregate it does not know with a `SourceError`, and the grid shows a column type it does not know as read-only text. Structs marked `#[non_exhaustive]` may gain fields and are made with their constructors (`FetchRequest::new`, `Page::new`, `TreePlace::new` and the like). Structs with public fields (`ViewQuery`, `GridViewState`, `GridTheme`, `Capabilities`, `PagedConfig`, `ColumnSpec`, `ImportOptions`, `ExportOptions` and others) may gain fields too, each with a default: build them from their default or a constructor, as a literal ending in `..Default::default()` or `..ImportOptions::new(',')`, and do not destructure them without `..`. Every enum not marked (`Value`, `Format`, `Rule`, `Condition`, `Count`, `Axis` among them) is fixed for 1.x: a new variant waits for 2.0. So are the small structs with neither a default nor a constructor, written whole (`CellRef`, `RangeRef`, `ColumnLayout`, `TreeSpec`). New methods, functions and trait methods with a default may be added at any time.
- **Saved views.** A `GridViewState` serialized by one 1.x version reads in every later one: fields are only added, each with a default, and a field a reader does not know is skipped. A view saved by a newer version reads in an older one as long as it holds nothing the older one lacks a variant for (a new kind of pivot row, say). A view restored over a table that changed since leaves out what the table no longer has, and says so.
- **Semantics.** Every executor and source follows the rules in [`docs/spec/semantics.md`](docs/spec/semantics.md): nulls last both ways, not-a-number after numbers and before nulls, ties broken by row ID, search that ignores case and accents, UTC date-times, aggregates that skip nulls. A change to them is a breaking change. `grid_query::semantics` states them as cases a source can be run through.
- **Not covered.** Items marked `#[doc(hidden)]`, which are public only for the workspace's own crates, examples and tests; the exact wording of messages, refusals and errors (do not depend on the text); pixel output, colors taken from the component library's theme and the layout of what is drawn; and performance numbers.
- **Toolchain.** The workspace declares Rust 1.98 as the oldest toolchain it supports (`rust-version` in `Cargo.toml`); it is built and checked with the current stable one. Raising it is not a breaking change, and is said in `CHANGELOG.md`.

## Develop

```sh
cargo test            # headless crates; no GPU needed
cargo test --workspace  # adds the view crate, in a headless window
cargo clippy --all-targets -- -D warnings
cargo xtask deps      # headless crates stay headless
cargo xtask sizes     # every file under 20 KB
```

The end-to-end run drives every feature of the demo and the playground through the window's input, offscreen, and records a video of each failure under `runs/grid/`: `cargo run -p grid-gpui --example e2e`, or `qa/ci/run.sh` for the tests and the run together. The Grid QA workflow runs it nightly and by hand on GitHub's Linux and Windows machines, and on macOS for a release's pull request or by hand; `qa/ci/README.md` has the details.

The specification is in `docs/spec.md`. `CONTRIBUTING.md` says how to build and check a change.

## Licence

Copyright 2026 Anud Inc. Isonomic Grid is free software, licensed under the GNU General
Public License, version 3 or (at your option) any later version (`GPL-3.0-or-later`).
See [LICENSE](LICENSE).
