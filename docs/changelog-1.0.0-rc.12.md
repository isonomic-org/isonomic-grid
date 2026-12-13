# Changelog for 1.0.0-rc.9 to 1.0.0-rc.12

Those releases, newest first. Later changes are in [`CHANGELOG.md`](../CHANGELOG.md); earlier ones in [`changelog-1.0.0-rc.8.md`](changelog-1.0.0-rc.8.md).

## 1.0.0-rc.12, 9 December 2026

The twelfth release candidate for 1.0.0. It finishes master and detail: an arrow to press on a row that can show a band, Alt+Enter, a region named for its row for assistive technology, and no band under the wrong row after an insert or delete. Pin it by commit or tag.

### Added

- A row that can show a detail band has an arrow at the start of its first cell (▸ ▾, hollow ▹ ▿ in a tree or pivot; none where that cell is a yes-or-no box); a press on it opens and closes the band. Pinned rows show no band, and `toggle_detail` opens none on them. Alt+Enter (`grid::ToggleDetail`) does so from the keyboard, in a tree view too, where Alt+Right and Alt+Left keep opening and closing tree rows.
- The band's element sits in a region named for its row for assistive technology; `AccessibleNode::details` says whether a row's details are open, told as the first cell's description and, on a row with no tree of its own, as its expanded state.

### Changed

- The paged part of `INTEGRATION.md` is in `docs/integration-paged.md`, and B9 and B11 of the specification are in `docs/spec/interaction.md`; the text is the same.

### Fixed

- A detail band no longer shows under the wrong row in the frame a row is added or deleted above it.
- A cell's drawn text follows a band opened or rows pinned at once, though the row's data did not change.
- The focused grid's text for assistive technology gives the active cell's text without a tree's arrows.

## 1.0.0-rc.11, 9 December 2026

The eleventh release candidate for 1.0.0. It brings master and detail: a band under a row that the host fills with its own element, opened and closed by the row's ID. Pin it by commit or tag.

### Added

- Master and detail: `GridState::set_detail_rems`, `detail_rems`, `set_detail_open`, `is_detail_open`, `toggle_detail`, and `GridView::set_detail(|id, window, cx| element)` for the host's element under an open row, held by row ID; Alt+Right and Alt+Left open and close it. `GridLayout::reveal_cell(view, (row, column), height)` reveals a cell no taller than a height.

### Changed

- A row with its detail band open is taller by the band; `GridView::cell_bounds` gives its cells' own height, and moving onto it shows its cells.
- `GridState::set_row_open(row, open, cx)` on a data row opens or closes its detail band when rows have bands (it did nothing there before). Pinned rows show no band and are not made taller.

## 1.0.0-rc.10, 9 December 2026

The tenth release candidate for 1.0.0, an API pass before 1.0: the structs a host builds that may gain fields are built with constructors (or literals ending in `..Default::default()`), and the types a host reads and the enums that may grow are non-exhaustive, so later additions do not break hosts. Pin it by commit or tag.

### Breaking

Structs a host builds or reads that may gain fields no longer break hosts when they do:

- Built with a constructor, marked `#[non_exhaustive]`: `Page::new(rows, count)` with `.with_totals(..)` and `.with_tree(..)`; `TreePlace::new(depth, children, open)`; `FetchRequest::new(query, group_path, page)`; `FacetRequest::new(query, column, needle, limit)`; `FindRequest::new(query, columns, needle, from, step)`; `FindMatch::new(id, column, row, column_at)`; `PivotColumn::new(path, value)`; `PivotOrder::new(column, direction)`; `PivotRow::new(depth, path, count, open, cells)`; `ViewResult::new(rows, matched, totals)` (and `Default`); `ColumnGroup::new(title, columns)`; `ImportColumn` (built with its `named`, `at` and `inferred` as before). `PivotSpec::new(rows, columns, values)` with `.with_totals(..)` and `.with_row_order(..)` is new too.
- Read only, marked `#[non_exhaustive]` (a pattern on them ends in `..`, as one on a received `FetchRequest`, `FacetRequest` or `FindRequest` does): `HeaderSpan`, `PagedRow`, `PagedGroup`, `Polled`, `Settled`, `RowStatus`, `Summary`, `StatusLine`, `StatusText`, `Copied`, `Outgoing`, `DrillThrough`; `Export` (built with `Export::new`) and `TreeNode` (`TreeNode::new`) too.
- Enums that may gain variants, marked `#[non_exhaustive]` (a match ends in `_ =>`): `PageRow`, `PageRequest`, `Density`, `PivotRowRef`, `EditorKind`.
- Structs with a `Default` stay open to struct literals that end in `..Default::default()`: `ViewQuery`, `Capabilities`, `GridViewState`, `PivotSpec`, `PivotTotals`, `PagedConfig`, `FindReply`, and now `Facet` (`ViewResult` and `TreePlace` have a `Default` but are built with `new`). Small complete types stay plain, with new constructors: `SortKey::new(column, direction)`, `Aggregate::new(column, function)`; so do the core data types matched everywhere (`Value`, `ColumnType`, `ViewRow`, `Filter`, `Condition`, `AggregateFn`, `Compare`, `Count`).

```rust
// Before                                              // Now
Page { rows, count: Count::Exact(n), totals, tree }    Page::new(rows, Count::Exact(n)).with_totals(totals).with_tree(tree)
FetchRequest { query, group_path, page }               FetchRequest::new(query, group_path, page)
PivotColumn { path: vec![], value: 0 }                 PivotColumn::new(vec![], 0)
match row { PageRow::Data { .. } => .., PageRow::Group { .. } => .. }   // add `_ => ..`
Capabilities { filter: true, sort: true, ..Default::default() }         // unchanged
```

## 1.0.0-rc.9, 9 December 2026

The ninth release candidate for 1.0.0. Tree data works over a paged source that lays the tree out, a saved view keeps the selection, the pinned rows, the scroll and the rows' density, and rows come in three densities. Pin it by commit or tag.

### Added

- Row density: `GridState::set_density(Density, cx)` with `grid_core::Density` (`Compact`, `Normal`, `Comfortable`), kept by `GridViewState::density`; text and boxes sit in the middle of the row.
- Tree data over a paged source: `Capabilities::tree`, `Page::tree` with a `TreePlace { depth, children, open }` per row, answered by `MemorySource::fetch`; `PagedRow::tree`; the grid draws and opens a paged tree as over a table.
- A saved view keeps the selected ranges, the pinned rows and where the view is scrolled: `GridViewState::selection` (`RangeRef`), `pinned_top`, `pinned_bottom` and `scroll_anchor`, found again by row and column IDs; `Skipped::Selection` for a range corner or anchor that is gone.

### Changed

- `Page` has a new field, `tree`, and `Capabilities` one, `tree`; `PagedRow` one, `tree`: literals name them or end in `..Default::default()` where they can.
- A cell's text, a placeholder bar and a yes-or-no box sit in the middle of the row rather than at a fixed padding from its top (the same at the normal density).
- In a paged tree any answered cell edit fetches the shown rows again, as under a filter or sort.
- Over a paged source, a restored view's active cell is found among the rows loaded.
- `GridViewState` has new fields, `density`, `selection`, `pinned_top`, `pinned_bottom` and `scroll_anchor`: a `GridViewState` written field by field names them or ends in `..Default::default()`. Restoring a view now sets the pinned rows and the density (a view saved before has none and is normal).
