# Changelog

## 1.0.0

The first version apps integrate against. See `INTEGRATION.md`.

- Every public item of every crate is documented, and each crate's front page has an example that runs as a test.
- `GridState::take_changes` hands the host what the view changed since the last call (edits, pastes, fills, rows, undo and redo), leaving out changes given to `receive`.
- `examples/demo.rs` in `grid-gpui` loads data, sorts, filters, selects, edits, undoes and takes the changes; `cargo test` runs its steps.
- The crates declare their repository, readme, keywords and the oldest toolchain they are checked with (Rust 1.98).
