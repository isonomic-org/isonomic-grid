# Changelog

## Unreleased

### Added

- Rows that live elsewhere. `grid_core::PagedSource` is the data source contract for a source that answers later: `start` a `SourceRequest` (a fetch or a batch of edits) under a `RequestId`, `poll` the `SourceReply`s. `grid_core::Immediate` makes any `DataSource` one.
- `grid_query::PagedRows`: the window over a paged source. It fetches the rows shown and a margin in blocks, keeps them up to a budget of rows and bytes (`PagedConfig`), lays out exact, lower-bound and unknown row counts, sends edits all or nothing and puts refused ones back. `grid_query::DelayedSource` answers after a delay on a clock a test moves.
- `GridState::paged` and `paged_with`: a grid over a `PagedSource`, with `poll_source`, `row_total`, `is_row_loaded`, `is_loading`, `is_paged` and `reload`. Rows not loaded draw as placeholders; sort, filter and search are run by the source; edits are pending until it answers. `INTEGRATION.md` has the steps and `examples/paged.rs` a source of ten million rows.

### Fixed

- Inserts are refused with `SourceError::Limit("row IDs")` once row IDs run out, instead of panicking or using an ID twice; restoring `RowId(u64::MAX)` is refused (#34, #35).
- A page range whose start is past its end is empty, and a page after a row with a very large limit runs to the end; both panicked.
- A date-time offset longer than two digits, with minutes past 59 or beyond 18:00 is a parse error; a long one panicked (#36).
- A checklist filter (`Filter::OneOf`) tests each row once, however many values it holds.
- Groups listed in an `Expansion` are looked up by hash, so many open or closed groups no longer cost time that grows with their square (`grid_core::OpenGroups`).
- A column whose ID an earlier column has is renamed to the first free ID of `a 2`, `a 3` and so on; before, it could not be named.
- A closed group whose key is not-a-number opens again.
- `GridState::set_query` and `GridState::group_by` refuse a query naming a column the table lacks with `GridEvent::Refused` and keep the view; before, the grid went empty without a word.

### Changed

- Resizing an item of a uniform `Axis` keeps it uniform, with the item as an exception (`grid_layout::Resized`); the axis becomes variable once more than an eighth of its items are resized. `Axis::Uniform` gains a `resized` field: build the variant with `Axis::uniform`.

## 1.0.0

The first version apps integrate against. See `INTEGRATION.md`.

- Every public item of every crate is documented, and each crate's front page has an example that runs as a test.
- `GridState::take_changes` hands the host what the view changed since the last call (edits, pastes, fills, rows, undo and redo), leaving out changes given to `receive`.
- `examples/demo.rs` in `grid-gpui` loads data, sorts, filters, selects, edits, undoes and takes the changes; `cargo test` runs its steps.
- The crates declare their repository, readme, keywords and the oldest toolchain they are checked with (Rust 1.98).
