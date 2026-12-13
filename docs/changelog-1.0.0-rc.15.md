# Changelog: 1.0.0-rc.14 and 1.0.0-rc.15

Moved from `CHANGELOG.md` to keep it small.

## 1.0.0-rc.15, 10 December 2026

The fifteenth release candidate for 1.0.0. Column types, filters, comparisons and aggregates may gain variants after 1.0, so later versions can add column types and named filters and aggregates without a break; `ColumnSpec::type_name` is reserved for a registered type. Pin it by commit or tag.

### Breaking

- `ColumnType`, `Filter`, `Compare` and `AggregateFn` are `#[non_exhaustive]`. Before, a `match` on one of them could list its variants and nothing else. Now it must end with a wildcard arm (`_ => ...`), since a later version may add column types and named filters and aggregates. Building a value, naming a variant and matching with a wildcard are unchanged, so only an exhaustive `match` in a host breaks. A host implementing `DataSource` refuses a filter, compare or aggregate it does not know with a `SourceError` (for example `SourceError::Unsupported("this filter")`) rather than ignoring it.

### Added

- `ColumnSpec::type_name` names the registered type a `ColumnType::Custom` column holds, set with the `type_name` builder. It is `None` from `ColumnSpec::new` and in a column saved without it; a later version looks it up in a registry, and until then it is only kept.

## 1.0.0-rc.14, 9 December 2026

The fourteenth release candidate for 1.0.0. It readies the public API for 1.0: five enums that may gain variants are non-exhaustive, a Stability section says what 1.0 promises, the main entry points carry examples that run, and a performance baseline measures scroll, sort and edit. A big table's rows keep up with fast edits. Pin it by commit or tag.

### Breaking

- `DatePreset`, `Move`, `Hit`, `ViewRow` and `Mark` are `#[non_exhaustive]`. Before, a `match` on one of them could list its variants and nothing else. Now it must end with a wildcard arm (`_ => ...`), since a later version may add variants. Building a value, naming a variant and matching with a wildcard are unchanged, so only an exhaustive `match` in a host breaks.

### Added

- A performance baseline for 1.0 (`docs/perf-baseline.md`): `cargo xtask perf` times a frame's reading of the visible cells, sorts by an integer and a text column, a cell edit and a 1,000-cell paste and fill with their undo, each followed by the view worked out again, at 100,000 and 1,000,000 rows, and gives each median as a ratio to a reference pass measured in the same run (summing 1,000,000 integers in a plain vector). The `frames` example gives its means as ratios to the same reference. The example's tests check its counters, not times.
- Examples that run as tests on `Table`, `ViewQuery`, `PagedSource`, `GridViewState`, `MemorySource`, `DelayedSource`, `GridState::new`, `GridState::paged`, `GridView::new` and `GridTheme`; the view's run in a headless window.
- A Stability section in `README.md`: what 1.0 promises and what it does not.
- A saved view as this version writes it, kept in the tests, so a later version that reads it differently fails them.

### Fixed

- Over a big table, edits faster than a run of the query start it again twice at most; then it ends over the table it began with, its rows are shown in step with the table, and it runs again, so the rows are never held back for good.
- `row_move_refusal` gives the lasting reason first: a read-only table says so before "rows cannot be moved while they are being worked out", and so does a sorted, grouped or tree view.
- `GridView::header_point` gives the middle of the column's title with no rows too, and `None` for a column not in view; it used the first row's cell, and the grid's left edge without one.
- Over a paged source, a cell of a row not loaded when its edit was sent shows the edit once its row loads, pending until the source answers, and a refused one stays marked failed with the value refused until dismissed, as a loaded cell does. Before, it showed what the source held, and a refusal left no failed mark.
- A gather whose pages come back out of order keeps the request of the page that found the end with that end.

### Changed

- `GridView::header_point` returns `None` for a column with no part in view; scroll it into view first.
- The component library is at 94ece24, past the removal of its former component names (none of which the grid used). Hosts move both revisions in their stanzas, as `INTEGRATION.md` says.
- `GridView::painted_cells`, `take_line_counts`, `take_line_peak` and `deferred_lines`, which count what the renderer shaped and painted for timing it, are hidden from the documentation and not covered by the stability promise. They still work.
- `grid_layout::SumsBox`, the opaque prefix sums inside `Axis::Variable`, is hidden from the documentation.
- `GridState::marks_mut` is hidden from the documentation and not covered by the stability promise: marks changed through it fall out of step with the edits the grid sent. Save through `send_changes` and `settle_changes`.
