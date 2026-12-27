# Responsive columns as built

Part of the specification; the index is [`docs/spec.md`](../spec.md). Columns in general are in [`view.md`](view.md) (B7).

A column given a priority with `GridState::set_column_priority` folds away when the grid is narrower than its columns: those with the largest numbers fold first, and of two alike the later one. A column with no priority, as every column starts, never folds, nor does a pinned one; one column always stays. Folding is a view rule, not a change: the query, its sort and its filter are as they were, and the folded columns are not among `hidden_columns`.

- **Where folding is decided.** Each frame, from the grid's width in rems (`grid_layout::folded_columns`, headless). A folded column comes back only when the rest fit with `FOLD_SLACK_REMS` (one rem) to spare, so a width that wavers about the fold does not fold and unfold it each frame. Widening brings columns back in priority order, each in its place at its width. `GridState::folded_columns` says what the last frame folded.
- **The band.** While columns are folded and the host draws no detail of its own (`GridView::set_detail`), each row can open a band under it listing the folded columns as title and value, a line per column, the values as their cells would show them (`GridState::folded_values`). It opens and closes as a detail band does: the arrow in the row's first cell, Alt with Right and Left, or Alt with Enter; the first cell tells assistive technology whether it is open, and the band is a region holding a description list.
- **The active cell** on a column that folds goes to its neighbour, on the same row.
- **Saved views** keep the folded columns where they were, at their widths.

Not built: a highest-priority column shrinking below its width on a grid narrower than it (the grid scrolls instead); folded values over a paged source (the band is empty); a host's own detail and the folded columns together (the host's wins).
